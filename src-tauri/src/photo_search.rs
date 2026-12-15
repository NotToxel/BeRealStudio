use anyhow::{ensure, Context, Result};
use fast_image_resize::{
    images::{Image, ImageRef},
    FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer,
};
use image::RgbImage;
use ort::{
    session::{builder::GraphOptimizationLevel, Session},
    value::Tensor,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{BufReader, BufWriter, Read, Seek, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};
use tokenizers::{Tokenizer, TruncationParams};

use crate::pipeline::photo_edits::open_upright;

pub const MODEL_VERSION: &str = "clip-vit-b32-6b7c523-v1";
const MODEL_BASE: &str = "https://huggingface.co/Xenova/clip-vit-base-patch32/resolve/6b7c523703ae26e39be4b03774966f8571c7f523";
pub const DIMENSIONS: usize = 512;
const IMAGE_SIZE: usize = 224;
pub const COLOR_COUNT: usize = 12;
pub type Embedding = [f32; DIMENSIONS];
pub type Palette = [f32; COLOR_COUNT];

pub struct ModelFile {
    pub name: &'static str,
    pub bytes: u64,
    hash: &'static str,
}

pub const MODEL_FILES: [ModelFile; 3] = [
    ModelFile {
        name: "tokenizer.json",
        bytes: 2_224_119,
        hash: "f7f3b7af117d467b58374797691a6438d3e6b9e9cef800dfd5dced7f697a90cd",
    },
    ModelFile {
        name: "text_model_quantized.onnx",
        bytes: 64_504_507,
        hash: "73baab855d406190da9faa498cfedf65f15cf309f4cc7385b7b032e6d08e5c3a",
    },
    ModelFile {
        name: "vision_model_quantized.onnx",
        bytes: 89_117_001,
        hash: "583fd1110a514667812fee7d684952aaf82a99b959760c8d7dca7e0ab9839299",
    },
];

pub const GPU_MODEL_FILE: ModelFile = ModelFile {
    name: "vision_model_fp16.onnx",
    bytes: 176_080_659,
    hash: "35c4e0fb0aeee527dcde1693520b214a34424a786babd530f35366bad5844efd",
};

pub fn gpu_supported() -> bool {
    #[cfg(target_os = "windows")]
    {
        use ort::execution_providers::{DirectMLExecutionProvider, ExecutionProvider};
        DirectMLExecutionProvider::default()
            .is_available()
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "windows"))]
    false
}

impl ModelFile {
    pub fn url(&self) -> String {
        let subdir = if self.name.ends_with(".onnx") {
            "onnx/"
        } else {
            ""
        };
        format!("{MODEL_BASE}/{subdir}{}", self.name)
    }

    pub fn verify(&self, path: &Path) -> Result<()> {
        let mut file = fs::File::open(path)?;
        ensure!(
            file.metadata()?.len() == self.bytes,
            "Incomplete model file"
        );
        let mut hash = Sha256::new();
        let mut buffer = [0; 64 * 1024];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
        }
        self.verify_download(self.bytes, hash)
    }

    pub fn verify_download(&self, bytes: u64, hash: Sha256) -> Result<()> {
        ensure!(bytes == self.bytes, "Incomplete model file");
        ensure!(
            format!("{:x}", hash.finalize()) == self.hash,
            "Model checksum mismatch"
        );
        Ok(())
    }
}

fn load_session(path: &Path, threads: usize) -> Result<Session> {
    Ok(Session::builder()?
        .with_optimization_level(GraphOptimizationLevel::Level3)?
        .with_intra_threads(threads)?
        .with_intra_op_spinning(false)?
        .commit_from_file(path)?)
}

pub struct TextEncoder {
    tokenizer: Tokenizer,
    model: Session,
}

impl TextEncoder {
    pub fn load(dir: &Path) -> Result<Self> {
        let mut tokenizer =
            Tokenizer::from_file(dir.join(MODEL_FILES[0].name)).map_err(anyhow::Error::msg)?;
        tokenizer
            .with_truncation(Some(TruncationParams {
                max_length: 77,
                ..Default::default()
            }))
            .map_err(anyhow::Error::msg)?;
        let model = load_session(&dir.join(MODEL_FILES[1].name), 2)?;
        Ok(Self { tokenizer, model })
    }

    pub fn encode(&mut self, phrase: &str) -> Result<Embedding> {
        let prompt = format!("a photo of {phrase}");
        let encoded = self
            .tokenizer
            .encode(prompt, true)
            .map_err(anyhow::Error::msg)?;
        let size = [1, encoded.len()];
        let ids = Tensor::from_array((
            size,
            encoded
                .get_ids()
                .iter()
                .map(|&id| i64::from(id))
                .collect::<Vec<_>>(),
        ))?;
        let outputs = self.model.run(ort::inputs!["input_ids" => ids])?;
        normalize(outputs["text_embeds"].try_extract_tensor::<f32>()?.1)
    }
}

pub struct VisionEncoder {
    session: Session,
    model: PathBuf,
    gpu: bool,
}

impl VisionEncoder {
    pub fn load(dir: &Path, gpu_enabled: bool) -> Result<Self> {
        let model = dir.join(MODEL_FILES[2].name);
        #[cfg(target_os = "windows")]
        if gpu_enabled {
            use ort::execution_providers::DirectMLExecutionProvider;
            let accelerated = (|| {
                Session::builder()?
                    .with_optimization_level(GraphOptimizationLevel::Level3)?
                    .with_memory_pattern(false)?
                    .with_parallel_execution(false)?
                    .with_intra_threads(4)?
                    .with_intra_op_spinning(false)?
                    .with_execution_providers([DirectMLExecutionProvider::default()
                        .build()
                        .error_on_failure()])?
                    .commit_from_file(dir.join(GPU_MODEL_FILE.name))
            })();
            match accelerated {
                Ok(session) => {
                    return Ok(Self {
                        session,
                        model,
                        gpu: true,
                    })
                }
                Err(error) => log::info!("Photo indexing will use the CPU: {error}"),
            }
        }
        let _ = gpu_enabled;
        Ok(Self {
            session: Self::cpu(&model)?,
            model,
            gpu: false,
        })
    }

    fn cpu(model: &Path) -> Result<Session> {
        let threads = std::thread::available_parallelism()
            .map_or(2, |n| n.get().saturating_sub(2).clamp(1, 8));
        load_session(model, threads)
    }

    pub fn device(&self) -> &'static str {
        if self.gpu {
            "gpu"
        } else {
            "cpu"
        }
    }

    pub fn encode(&mut self, photos: &[&PreparedPhoto]) -> Result<Vec<PhotoFeatures>> {
        match self.run(photos) {
            Err(error) if self.gpu => {
                log::warn!("GPU photo indexing failed; retrying on the CPU: {error}");
                self.session = Self::cpu(&self.model)?;
                self.gpu = false;
                self.run(photos)
            }
            result => result,
        }
    }

    fn run(&mut self, photos: &[&PreparedPhoto]) -> Result<Vec<PhotoFeatures>> {
        let stride = 3 * IMAGE_SIZE * IMAGE_SIZE;
        let mut input = Vec::with_capacity(photos.len() * stride);
        for photo in photos {
            input.extend_from_slice(&photo.input);
        }
        let tensor = Tensor::from_array(([photos.len(), 3, IMAGE_SIZE, IMAGE_SIZE], input))?;
        let outputs = self.session.run(ort::inputs!["pixel_values" => tensor])?;
        let (_, values) = outputs["image_embeds"].try_extract_tensor::<f32>()?;
        ensure!(
            values.len() == photos.len() * DIMENSIONS,
            "Unexpected CLIP batch size"
        );
        values
            .chunks_exact(DIMENSIONS)
            .zip(photos)
            .map(|(row, photo)| {
                Ok(PhotoFeatures {
                    embedding: normalize(row)?,
                    colors: photo.colors,
                })
            })
            .collect()
    }
}

pub struct PreparedPhoto {
    input: Vec<f32>,
    colors: Palette,
}

impl PreparedPhoto {
    pub fn open(path: &Path) -> Option<Self> {
        let photo = open_upright(path).ok()?.into_rgb8();
        let (width, height) = photo.dimensions();
        let scale = 512. / f64::from(width.max(height));
        let width_out = (f64::from(width) * scale).round().max(1.) as u32;
        let height_out = (f64::from(height) * scale).round().max(1.) as u32;
        let source = ImageRef::new(width, height, photo.as_raw(), PixelType::U8x3).ok()?;
        let mut target = Image::new(width_out, height_out, PixelType::U8x3);
        Resizer::new()
            .resize(
                &source,
                &mut target,
                &ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear)),
            )
            .ok()?;
        let rgb = RgbImage::from_raw(width_out, height_out, target.into_vec())?;
        Some(Self {
            input: Self::input(&rgb),
            colors: color_profile(&rgb),
        })
    }

    fn input(image: &RgbImage) -> Vec<f32> {
        let side = IMAGE_SIZE as u32;
        // Fit the whole frame so subjects near the edge of a BeReal stay visible.
        let thumbnail = image::imageops::thumbnail(image, side, side);
        let mut framed = RgbImage::from_pixel(side, side, image::Rgb([123, 117, 104]));
        image::imageops::replace(
            &mut framed,
            &thumbnail,
            i64::from((side - thumbnail.width()) / 2),
            i64::from((side - thumbnail.height()) / 2),
        );
        let mean = [0.481_454_67, 0.457_827_5, 0.408_210_72];
        let std = [0.268_629_55, 0.261_302_6, 0.275_777_1];
        let mut input = Vec::with_capacity(3 * IMAGE_SIZE * IMAGE_SIZE);
        for channel in 0..3 {
            input.extend(
                framed
                    .pixels()
                    .map(|p| (f32::from(p[channel]) / 255. - mean[channel]) / std[channel]),
            );
        }
        input
    }
}

fn normalize(values: &[f32]) -> Result<Embedding> {
    let values: &Embedding = values.try_into().context("Invalid CLIP embedding size")?;
    let norm = dot(values, values).sqrt();
    ensure!(norm.is_finite() && norm > 0., "Invalid CLIP embedding");
    Ok(values.map(|value| value / norm))
}

pub fn dot(a: &Embedding, b: &Embedding) -> f32 {
    // Independent accumulation lanes let LLVM vectorize without reassociating
    // every term in a single floating-point sum.
    let mut lanes = [0.; 8];
    for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        for lane in 0..8 {
            lanes[lane] += a[lane] * b[lane];
        }
    }
    lanes.into_iter().sum()
}

pub struct PhotoFeatures {
    pub embedding: Embedding,
    pub colors: Palette,
}

#[derive(Serialize, Deserialize)]
struct FileStamp {
    size: u64,
    modified: SystemTime,
}

impl FileStamp {
    fn read(path: &Path) -> std::io::Result<Self> {
        let metadata = fs::metadata(path)?;
        Ok(Self {
            size: metadata.len(),
            modified: metadata.modified()?,
        })
    }
}

type CacheKey = [u8; 32];
const RECORD_SIZE: usize = 32 + (DIMENSIONS + COLOR_COUNT) * size_of::<f32>();

pub struct PhotoFile {
    path: PathBuf,
    key: CacheKey,
}

impl PhotoFile {
    pub fn open(path: PathBuf) -> Option<Self> {
        let stamp = FileStamp::read(&path).ok()?;
        let key = Self::key(&path, &stamp);
        Some(Self { path, key })
    }

    fn key(path: &Path, stamp: &FileStamp) -> CacheKey {
        let mut key = Sha256::new();
        key.update(path.as_os_str().as_encoded_bytes());
        key.update(stamp.size.to_le_bytes());
        let (seconds, nanos) = match stamp.modified.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(value) => (value.as_secs() as i64, value.subsec_nanos() as i32),
            Err(error) => (
                -(error.duration().as_secs() as i64),
                -(error.duration().subsec_nanos() as i32),
            ),
        };
        key.update(seconds.to_le_bytes());
        key.update(nanos.to_le_bytes());
        key.finalize().into()
    }

    pub fn prepare(&self) -> Option<PreparedPhoto> {
        PreparedPhoto::open(&self.path)
    }

    pub fn unchanged(&self) -> bool {
        FileStamp::read(&self.path).is_ok_and(|stamp| Self::key(&self.path, &stamp) == self.key)
    }

    fn legacy_features(&self, dir: &Path) -> Option<PhotoFeatures> {
        #[derive(Deserialize)]
        struct LegacyPhoto {
            stamp: FileStamp,
            features: LegacyFeatures,
        }
        #[derive(Deserialize)]
        struct LegacyFeatures {
            embedding: Vec<f32>,
            colors: Palette,
        }
        let name = format!(
            "{:x}",
            Sha256::digest(self.path.as_os_str().as_encoded_bytes())
        );
        let file = File::open(dir.join(name)).ok()?;
        let old: LegacyPhoto = serde_json::from_reader(BufReader::new(file)).ok()?;
        if Self::key(&self.path, &old.stamp) != self.key {
            return None;
        }
        Some(PhotoFeatures {
            embedding: old.features.embedding.try_into().ok()?,
            colors: old.features.colors,
        })
    }
}

/// Each completed batch is appended to a single archive file. Fixed-size
/// records let a retry discard an interrupted trailing write and reuse the rest.
pub struct PhotoCache {
    records: HashMap<CacheKey, PhotoFeatures>,
    writer: BufWriter<File>,
    legacy: PathBuf,
}

impl PhotoCache {
    pub fn open(path: &Path, legacy: PathBuf) -> Result<Self> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        let disk_length = file.metadata()?.len();
        let length = disk_length / RECORD_SIZE as u64 * RECORD_SIZE as u64;
        let mut records = HashMap::new();
        let mut reader = BufReader::new(&mut file);
        let mut buffer = [0; RECORD_SIZE];
        for _ in 0..length / RECORD_SIZE as u64 {
            reader.read_exact(&mut buffer)?;
            let key = buffer[..32].try_into()?;
            let mut values = buffer[32..]
                .chunks_exact(4)
                .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
            let embedding = std::array::from_fn(|_| values.next().unwrap_or_default());
            let colors = std::array::from_fn(|_| values.next().unwrap_or_default());
            if embedding
                .iter()
                .chain(&colors)
                .all(|value| value.is_finite())
            {
                records.insert(key, PhotoFeatures { embedding, colors });
            }
        }
        if disk_length != length {
            file.set_len(length)?;
        }
        file.seek(std::io::SeekFrom::End(0))?;
        Ok(Self {
            records,
            writer: BufWriter::new(file),
            legacy,
        })
    }

    pub fn reuse(&mut self, file: &PhotoFile) -> Result<Option<PhotoFeatures>> {
        if let Some(features) = self.records.remove(&file.key) {
            return Ok(Some(features));
        }
        let legacy = file.legacy_features(&self.legacy);
        if let Some(features) = &legacy {
            self.append(file, features)?;
        }
        Ok(legacy)
    }

    pub fn append(&mut self, file: &PhotoFile, features: &PhotoFeatures) -> Result<()> {
        self.writer.write_all(&file.key)?;
        for value in features.embedding.iter().chain(&features.colors) {
            self.writer.write_all(&value.to_le_bytes())?;
        }
        Ok(())
    }

    pub fn checkpoint(&mut self) -> Result<()> {
        Ok(self.writer.flush()?)
    }
}

pub fn color_query(query: &str) -> Option<usize> {
    let query = query.trim().to_ascii_lowercase();
    let query = query
        .strip_prefix("colour:")
        .or_else(|| query.strip_prefix("color:"))
        .unwrap_or(&query)
        .trim();
    Some(match query {
        "red" => 0,
        "orange" => 1,
        "yellow" => 2,
        "green" => 3,
        "cyan" | "teal" => 4,
        "blue" => 5,
        "purple" | "violet" => 6,
        "pink" | "magenta" => 7,
        "brown" => 8,
        "black" => 9,
        "gray" | "grey" => 10,
        "white" => 11,
        _ => return None,
    })
}

fn color_profile(image: &RgbImage) -> [f32; COLOR_COUNT] {
    let small = image::imageops::thumbnail(image, 64, 64);
    let mut histogram = [0.; COLOR_COUNT];
    let weight = 1. / (small.width() * small.height()) as f32;
    for pixel in small.pixels() {
        let [r, g, b] = pixel.0.map(|c| f32::from(c) / 255.);
        let max = r.max(g).max(b);
        let spread = max - r.min(g).min(b);
        let saturation = spread / max.max(f32::EPSILON);
        let bin = if max < 0.16 {
            9
        } else if saturation < 0.18 {
            if max > 0.78 {
                11
            } else {
                10
            }
        } else {
            let hue = if max == r {
                ((g - b) / spread).rem_euclid(6.)
            } else if max == g {
                (b - r) / spread + 2.
            } else {
                (r - g) / spread + 4.
            } * 60.;
            match hue as u32 {
                10..=55 if max < 0.60 => 8,
                16..=42 => 1,
                43..=69 => 2,
                70..=164 => 3,
                165..=194 => 4,
                195..=254 => 5,
                255..=289 => 6,
                290..=344 => 7,
                _ => 0,
            }
        };
        histogram[bin] += weight;
    }
    histogram
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dominant_color_uses_the_image_pixels() {
        let photo = RgbImage::from_pixel(20, 10, image::Rgb([40, 90, 210]));
        let profile = color_profile(&photo);
        assert!((profile[color_query("colour:blue").unwrap()] - 1.).abs() < 0.000_01);
        assert_eq!(profile[color_query("white").unwrap()], 0.);
        assert!(color_query("blue car").is_none());
    }

    #[test]
    fn archive_cache_reuses_prior_indexes_and_invalidates_changed_views() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("front.jpg");
        fs::write(&path, b"fixture")?;
        let old_key = format!("{:x}", Sha256::digest(path.as_os_str().as_encoded_bytes()));
        let old_file = dir.path().join(old_key);
        serde_json::to_writer(
            File::create(&old_file)?,
            &serde_json::json!({
                "stamp": FileStamp::read(&path)?,
                "features": { "embedding": vec![0.5; DIMENSIONS], "colors": vec![0.1; COLOR_COUNT] }
            }),
        )?;
        let photo = PhotoFile::open(path.clone()).unwrap();
        let cache_file = dir.path().join("archive.bin");
        let mut first = PhotoCache::open(&cache_file, dir.path().into())?;
        assert_eq!(first.reuse(&photo)?.unwrap().embedding[0], 0.5);
        first.checkpoint()?;
        drop(first);
        fs::remove_file(old_file)?;

        let mut reopened = PhotoCache::open(&cache_file, dir.path().into())?;
        assert_eq!(reopened.reuse(&photo)?.unwrap().colors[0], 0.1);
        fs::write(&path, b"new version of fixture")?;
        let changed = PhotoFile::open(path).unwrap();
        assert!(!photo.unchanged());
        assert!(reopened.reuse(&changed)?.is_none());
        Ok(())
    }
}

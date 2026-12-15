import type { ProcessingStage } from './types';

const labels: Record<ProcessingStage, string> = {
  Starting: 'Starting',
  Publishing: 'Saving output',
  Extracting: 'Extracting archive',
  Scanning: 'Scanning source',
  Parsing: 'Reading posts',
  Converting: 'Converting photos',
  Compositing: 'Compositing photos',
  WritingExif: 'Writing metadata',
  Cleanup: 'Cleaning up',
  Complete: 'Complete',
  LoadingAudio: 'Analyzing audio',
  Geocoding: 'Resolving locations',
  RenderingFrames: 'Rendering frames',
  EncodingVideo: 'Encoding video',
};

export function processingStageLabel(stage: ProcessingStage): string {
  return labels[stage] ?? stage;
}

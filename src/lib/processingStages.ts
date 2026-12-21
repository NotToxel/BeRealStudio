import type { ProcessingStage } from './types';

const labels: Record<ProcessingStage, string> = {
  Starting: 'Starting',
  Publishing: 'Saving Output',
  Extracting: 'Extracting Archive',
  Scanning: 'Scanning Source',
  Parsing: 'Reading Posts',
  Converting: 'Converting Photos',
  Compositing: 'Compositing Photos',
  WritingExif: 'Writing Metadata',
  Cleanup: 'Cleaning Up',
  Complete: 'Complete',
  LoadingAudio: 'Analyzing Audio',
  Geocoding: 'Resolving Locations',
  RenderingFrames: 'Rendering Frames',
  EncodingVideo: 'Encoding Video',
};

export function processingStageLabel(stage: ProcessingStage): string {
  return labels[stage] ?? stage;
}

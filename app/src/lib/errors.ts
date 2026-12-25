import type { AppError } from '../types/AppError';
import type { ErrorCode } from '../types/ErrorCode';

export interface ErrorDisplay {
  headline: string;
  sub: string;
}

export function getErrorDisplay(err: AppError | ErrorCode | string | unknown): ErrorDisplay {
  const code: string =
    typeof err === 'object' && err !== null && 'code' in err
      ? String((err as AppError).code)
      : typeof err === 'string'
      ? err
      : 'internal';

  switch (code.toLowerCase()) {
    case 'disk_full':
    case 'diskfull':
      return {
        headline: 'The output drive ran out of space.',
        sub: 'Stopped early. The partial file was deleted. Your original is safe.',
      };
    case 'permission_denied':
    case 'permissiondenied':
      return {
        headline: "FrameForge can't write to this folder.",
        sub: 'Choose another output folder and retry.',
      };
    case 'encoder_failed':
    case 'encoderfailed':
      return {
        headline: 'The encoder failed to start.',
        sub: 'Retried on CPU or encoder configuration failed.',
      };
    case 'not_a_video':
    case 'notavideo':
      return {
        headline: "This file isn't a video.",
        sub: 'It may be renamed or damaged.',
      };
    case 'unreadable':
      return {
        headline: "This file can't be read.",
        sub: 'The file header or streams are unreadable.',
      };
    case 'tools_missing':
    case 'toolsmissing':
      return {
        headline: 'FFmpeg is needed first.',
        sub: 'FFmpeg or FFprobe was not found.',
      };
    case 'tools_too_old':
    case 'toolstooold':
      return {
        headline: 'FFmpeg is too old.',
        sub: 'Version 6.1 or newer is required.',
      };
    case 'filter_unavailable':
    case 'filterunavailable':
      return {
        headline: 'A required filter is missing.',
        sub: 'This FFmpeg build does not include the needed filter.',
      };
    case 'preview_outdated':
    case 'previewoutdated':
      return {
        headline: 'Preview required first.',
        sub: 'Enhancement must be checked on real frames before export.',
      };
    case 'invalid_settings':
    case 'invalidsettings':
      return {
        headline: 'Invalid settings.',
        sub: 'The specified parameters cannot be applied.',
      };
    case 'profile_invalid':
    case 'profileinvalid':
      return {
        headline: 'Invalid profile.',
        sub: 'Profile definition is missing or corrupt.',
      };
    case 'unsupported_stream':
    case 'unsupportedstream':
      return {
        headline: 'Unsupported stream format.',
        sub: 'The video or audio stream cannot be processed.',
      };
    case 'cancelled':
      return {
        headline: 'Export cancelled.',
        sub: 'The partial output file was removed.',
      };
    case 'internal':
    default:
      return {
        headline: 'Something went wrong.',
        sub:
          typeof err === 'object' && err !== null && 'message' in err && (err as any).message
            ? String((err as any).message)
            : 'Details are in the log.',
      };
  }
}

/** Short text for a toast. Tauri rejects with an AppError object. */
export function errorMessage(err: unknown): string {
  if (typeof err === 'object' && err !== null && 'message' in err) {
    return String((err as { message: unknown }).message);
  }
  return String(err);
}

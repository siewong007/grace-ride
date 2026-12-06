import initStudioWasm, {
  WasmGrokBotAnimator,
  WasmGrokBotFrame,
  build_standalone_grokbot_svg,
  coords_to_bezier64_path,
  get_shape_path,
  initSync,
  lerp_coords_into,
  notification_anchor,
  static_grokbot_frame,
} from './pkg/studio/graceride_wasm_studio.js';
import { createWasmLoader } from './loader';

const studioLoader = createWasmLoader(
  () => new URL('./pkg/studio/graceride_wasm_studio_bg.wasm', import.meta.url).href,
  './pkg/studio/graceride_wasm_studio_bg.wasm',
  initStudioWasm,
  initSync,
  {
    WasmGrokBotAnimator,
    WasmGrokBotFrame,
    build_standalone_grokbot_svg,
    coords_to_bezier64_path,
    get_shape_path,
    lerp_coords_into,
    notification_anchor,
    static_grokbot_frame,
  },
);

export function ensureStudioWasm() {
  return studioLoader.ensure();
}

export function getStudioWasmSync() {
  return studioLoader.getSync();
}

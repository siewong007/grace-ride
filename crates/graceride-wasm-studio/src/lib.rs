use graceride_core::grokbot::{
    build_standalone_grokbot_svg as core_build_svg, coords_to_bezier64_path as core_coords_to_path,
    lerp_coords as core_lerp_coords, notification_anchor as core_notification_anchor,
    static_grokbot_frame as core_static_frame, FrameInput, GrokBotAnimator, GrokBotColor,
    GrokBotFace, GrokBotMove, GrokBotShape, RenderFrame, COORD_LEN, SHAPE_PATHS,
};
use wasm_bindgen::prelude::*;

fn parse_shape(s: &str) -> Result<GrokBotShape, JsValue> {
    GrokBotShape::parse_str(s).ok_or_else(|| JsValue::from_str(&format!("unknown shape: {s}")))
}

fn parse_face(s: &str) -> Result<GrokBotFace, JsValue> {
    GrokBotFace::parse_str(s).ok_or_else(|| JsValue::from_str(&format!("unknown face: {s}")))
}

fn parse_color(s: &str) -> Result<GrokBotColor, JsValue> {
    GrokBotColor::parse_str(s).ok_or_else(|| JsValue::from_str(&format!("unknown color: {s}")))
}

fn parse_move(s: &str) -> Result<GrokBotMove, JsValue> {
    GrokBotMove::parse_str(s).ok_or_else(|| JsValue::from_str(&format!("unknown move: {s}")))
}

#[wasm_bindgen]
pub struct WasmGrokBotFrame {
    body_d: Option<String>,
    wrap_transform: String,
    left_eye_d: String,
    left_eye_transform: String,
    right_eye_d: String,
    right_eye_transform: String,
    eye_opacity: f64,
    has_badge: bool,
    badge_cx: f64,
    badge_cy: f64,
    badge_r: f64,
    back: String,
    front: String,
    back_changed: bool,
    front_changed: bool,
}

impl From<RenderFrame> for WasmGrokBotFrame {
    fn from(f: RenderFrame) -> Self {
        let (has_badge, badge_cx, badge_cy, badge_r) = match f.badge {
            Some((cx, cy, r)) => (true, cx, cy, r),
            None => (false, 0.0, 0.0, 0.0),
        };
        Self {
            body_d: f.body_d,
            wrap_transform: f.wrap_transform,
            left_eye_d: f.left_eye_d,
            left_eye_transform: f.left_eye_transform,
            right_eye_d: f.right_eye_d,
            right_eye_transform: f.right_eye_transform,
            eye_opacity: f.eye_opacity,
            has_badge,
            badge_cx,
            badge_cy,
            badge_r,
            back: f.back,
            front: f.front,
            back_changed: f.back_changed,
            front_changed: f.front_changed,
        }
    }
}

#[wasm_bindgen]
impl WasmGrokBotFrame {
    #[wasm_bindgen(getter)]
    pub fn body_d(&self) -> Option<String> {
        self.body_d.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn wrap_transform(&self) -> String {
        self.wrap_transform.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn left_eye_d(&self) -> String {
        self.left_eye_d.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn left_eye_transform(&self) -> String {
        self.left_eye_transform.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn right_eye_d(&self) -> String {
        self.right_eye_d.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn right_eye_transform(&self) -> String {
        self.right_eye_transform.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn eye_opacity(&self) -> f64 {
        self.eye_opacity
    }

    #[wasm_bindgen(getter)]
    pub fn has_badge(&self) -> bool {
        self.has_badge
    }

    #[wasm_bindgen(getter)]
    pub fn badge_cx(&self) -> f64 {
        self.badge_cx
    }

    #[wasm_bindgen(getter)]
    pub fn badge_cy(&self) -> f64 {
        self.badge_cy
    }

    #[wasm_bindgen(getter)]
    pub fn badge_r(&self) -> f64 {
        self.badge_r
    }

    #[wasm_bindgen(getter)]
    pub fn back(&self) -> String {
        self.back.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn front(&self) -> String {
        self.front.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn back_changed(&self) -> bool {
        self.back_changed
    }

    #[wasm_bindgen(getter)]
    pub fn front_changed(&self) -> bool {
        self.front_changed
    }
}

#[wasm_bindgen]
pub struct WasmGrokBotAnimator {
    inner: GrokBotAnimator,
}

#[wasm_bindgen]
impl WasmGrokBotAnimator {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: &str) -> Self {
        Self {
            inner: GrokBotAnimator::new(seed),
        }
    }

    pub fn play(&mut self, mv: &str, now_ms: f64) -> Result<(), JsValue> {
        self.inner.play(parse_move(mv)?, now_ms);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        now_ms: f64,
        shape: &str,
        face: &str,
        color: &str,
        uid: &str,
        has_pointer: bool,
        ptr_x: f64,
        ptr_y: f64,
        ambient: bool,
    ) -> Result<WasmGrokBotFrame, JsValue> {
        let input = FrameInput {
            shape: parse_shape(shape)?,
            face: parse_face(face)?,
            color: parse_color(color)?,
            uid,
            pointer: if has_pointer {
                Some((ptr_x, ptr_y))
            } else {
                None
            },
            ambient,
        };
        Ok(self.inner.frame(now_ms, &input).into())
    }

    #[wasm_bindgen(getter)]
    pub fn busy(&self) -> bool {
        self.inner.busy()
    }
}

#[wasm_bindgen]
pub fn static_grokbot_frame(
    shape: &str,
    face: &str,
    color: &str,
    mv: &str,
    uid: &str,
) -> Result<WasmGrokBotFrame, JsValue> {
    let f = core_static_frame(
        parse_shape(shape)?,
        parse_face(face)?,
        parse_color(color)?,
        parse_move(mv)?,
        uid,
    );
    Ok(f.into())
}

#[wasm_bindgen]
pub fn notification_anchor(shape: &str) -> Result<Vec<f64>, JsValue> {
    let (x, y) = core_notification_anchor(parse_shape(shape)?);
    Ok(vec![x, y])
}

#[wasm_bindgen]
pub fn coords_to_bezier64_path(coords: &[f32]) -> String {
    core_coords_to_path(coords)
}

#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn lerp_coords_into(
    out: &mut [f32],
    a: &[f32],
    b: &[f32],
    t: f64,
    tx: f64,
    ty: f64,
    rot_rad: f64,
    scale: f64,
) -> Result<(), JsValue> {
    let out_arr: &mut [f32; COORD_LEN] =
        out.get_mut(..COORD_LEN)
            .and_then(|s| s.try_into().ok())
            .ok_or_else(|| JsValue::from_str("out coordinate buffer too small"))?;
    let a_arr: &[f32; COORD_LEN] = a
        .get(..COORD_LEN)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| JsValue::from_str("source a coordinate buffer too small"))?;
    let b_arr: &[f32; COORD_LEN] = b
        .get(..COORD_LEN)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| JsValue::from_str("source b coordinate buffer too small"))?;
    core_lerp_coords(out_arr, a_arr, b_arr, t, tx, ty, rot_rad, scale);
    Ok(())
}

#[wasm_bindgen]
pub fn get_shape_path(shape: &str) -> Result<String, JsValue> {
    let sh = parse_shape(shape)?;
    Ok(SHAPE_PATHS[sh as usize].to_string())
}

#[wasm_bindgen]
pub fn build_standalone_grokbot_svg(
    shape: &str,
    face: &str,
    color: &str,
    size: u32,
) -> Result<String, JsValue> {
    Ok(core_build_svg(
        parse_shape(shape)?,
        parse_face(face)?,
        parse_color(color)?,
        size,
    ))
}

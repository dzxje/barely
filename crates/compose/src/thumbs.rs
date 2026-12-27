//! Live pictures of other windows, drawn by the window manager on top of everything else in ours.
use smooth_shapes::{rect, Rect};
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows_numerics::Matrix3x2;

type Shared = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;

/// Not in the documentation, but what the system's own window switcher is made of. Without it
/// the pictures still work, only their corners are square.
fn shared() -> Option<Shared> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(147 as _))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Shared>(f))
    }
}

struct Tree {
    dev: IDCompositionDesktopDevice,
    host: IDCompositionVisual2,
    _target: IDCompositionTarget,
}

/// The way the glass around the pictures moves, `cubic-bezier(0.16, 1, 0.3, 1)`: how far it is after a part `t` of the time.
fn eased(t: f32) -> f32 {
    let at = |p1: f32, p2: f32, s: f32| 3.0 * (1.0 - s).powi(2) * s * p1 + 3.0 * (1.0 - s) * s * s * p2 + s.powi(3);
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if at(0.16, 0.3, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(1.0, 1.0, (lo + hi) / 2.0)
}
/// The same way in cubic pieces, which is all this compositor understands: when each one begins, and its factors.
fn pieces(from: f32, to: f32, time: f32) -> Vec<(f32, [f32; 4])> {
    // Shorter ones at the start, where it bends the most.
    const N: usize = 10;
    let knot = |i: usize| (i as f32 / N as f32).powi(2);
    let slope = |t: f32| {
        let (a, b) = ((t - 0.002).max(0.0), (t + 0.002).min(1.0));
        (eased(b) - eased(a)) / (b - a)
    };
    let piece = |i: usize| {
        let (t0, t1) = (knot(i), knot(i + 1));
        let (y0, y1, d) = (eased(t0), eased(t1), t1 - t0);
        let (m0, m1) = (slope(t0) * d, slope(t1) * d);
        let (way, u) = (to - from, d * time);
        (t0 * time, [from + way * y0, way * m0 / u, way * (3.0 * (y1 - y0) - 2.0 * m0 - m1) / (u * u), way * (2.0 * (y0 - y1) + m0 + m1) / (u * u * u)])
    };
    (0..N).map(piece).collect()
}

impl Tree {
    fn glide(&self, from: f32, to: f32, time: Duration) -> Result<IDCompositionAnimation> {
        unsafe {
            let a = self.dev.CreateAnimation()?;
            for (t, [k0, k1, k2, k3]) in pieces(from, to, time.as_secs_f32()) {
                a.AddCubic(t as f64, k0, k1, k2, k3)?;
            }
            a.End(time.as_secs_f64(), to)?;
            Ok(a)
        }
    }
    fn fade(&self, v: &IDCompositionVisual2, from: f32, to: f32, time: Duration) -> Result<()> {
        unsafe {
            let e = self.dev.CreateEffectGroup()?;
            e.SetOpacity(&self.glide(from, to, time)?)?;
            v.SetEffect(&e)
        }
    }
    /// All pictures at once, around a point.
    fn zoom(&self, centre: (f32, f32), from: f32, to: f32, time: Duration) -> Result<()> {
        unsafe {
            let s = self.dev.CreateScaleTransform()?;
            s.SetCenterX2(centre.0)?;
            s.SetCenterY2(centre.1)?;
            let a = self.glide(from, to, time)?;
            s.SetScaleX(&a)?;
            s.SetScaleY(&a)?;
            self.host.SetTransform(&s)
        }
    }
    fn still(&self) {
        unsafe {
            let _ = self.host.SetEffect(None);
            let _ = self.host.SetTransform(None);
        }
    }
    fn commit(&self) {
        unsafe {
            let _ = self.dev.Commit();
        }
    }
}

pub struct Thumbs {
    win: HWND,
    tree: Option<Tree>,
    shown: Vec<Pic>,
    /// They are on their way out, until then.
    gone: Option<Instant>,
}

struct Pic {
    source: isize,
    /// The place it was given, and the part of it that it fills.
    at: Rect,
    fills: Rect,
    k: f32,
    id: isize,
    /// Only with rounded corners.
    page: Option<IDCompositionVisual2>,
}

impl Thumbs {
    pub fn new(win: isize) -> Thumbs {
        let mut t = Thumbs { win: HWND(win as _), tree: None, shown: vec![], gone: None };
        // Takes a moment, which the first Alt+Tab should not have to wait for.
        t.tree();
        t
    }
    fn tree(&mut self) -> Option<&Tree> {
        if self.tree.is_none() {
            self.tree = unsafe {
                (|| -> Result<Tree> {
                    let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
                    let _target = dev.CreateTargetForHwnd(self.win, true)?;
                    let host = dev.CreateVisual()?;
                    _target.SetRoot(&host)?;
                    Ok(Tree { dev, host, _target })
                })()
                .ok()
            };
        }
        self.tree.as_ref()
    }
    /// What is shown next comes in together with its glass: call this first. See `Glass::pop_in`.
    pub fn enter(&mut self, centre: (f32, f32), time: Duration) {
        self.clear();
        if let Some(t) = self.tree().filter(|_| !time.is_zero()) {
            if t.fade(&t.host, 0.0, 1.0, time).and_then(|_| t.zoom(centre, 0.93, 1.0, time)).is_err() {
                t.still();
            }
        }
    }
    /// Go together with the glass, see `Glass::pop_out`.
    pub fn leave(&mut self, centre: (f32, f32), time: Duration) {
        if self.shown.is_empty() || self.gone.is_some() {
            return;
        }
        let round = !time.is_zero() && self.shown.iter().all(|p| p.page.is_some());
        match &self.tree {
            Some(t) if round && t.fade(&t.host, 1.0, 0.0, time).and_then(|_| t.zoom(centre, 1.0, 0.96, time)).is_ok() => {
                t.commit();
                self.gone = Some(Instant::now() + time);
            }
            _ => self.clear(),
        }
    }
    /// Whether these are the ones on show, and in their places.
    pub fn are(&self, list: &[(isize, Rect)]) -> bool {
        self.gone.is_none() && self.shown.len() == list.len() && self.shown.iter().zip(list).all(|(a, b)| a.source == b.0 && a.at == b.1)
    }
    pub fn leaving(&self) -> bool {
        self.gone.is_some()
    }
    /// Finish a `leave`. Returns when to call again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        if self.gone.is_some_and(|t| now >= t) {
            self.clear();
        }
        self.gone
    }
    /// Show exactly these windows at these places, in pixels of our window. Each is fitted inside its place.
    /// New ones take `fade` to appear.
    pub fn show(&mut self, list: &[(isize, Rect)], radius: f32, fade: Duration) {
        if self.gone.is_some() {
            self.clear();
        }
        if self.are(list) {
            return;
        }
        let mut old = std::mem::take(&mut self.shown);
        for (source, at) in list {
            // Starting over makes it blink, so one that has only moved is moved. Rounding to whole
            // pixels may have changed its size by one.
            let same = |p: &Pic| p.source == *source && (p.at.w - at.w).abs() < 1.5 && (p.at.h - at.h).abs() < 1.5;
            let pic = match old.iter().position(same) {
                Some(i) => Some(old.remove(i).moved(*at)),
                None => {
                    let pic = self.add(*source, *at, radius);
                    if let (Some(t), Some(v)) = (&self.tree, pic.as_ref().and_then(|p| p.page.as_ref()).filter(|_| !fade.is_zero())) {
                        let _ = t.fade(v, 0.0, 1.0, fade);
                    }
                    pic
                }
            };
            self.shown.extend(pic);
        }
        for p in old {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            t.commit();
        }
    }
    pub fn clear(&mut self) {
        self.gone = None;
        if self.shown.is_empty() {
            return;
        }
        for p in std::mem::take(&mut self.shown) {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            t.still();
            t.commit();
        }
    }
    fn drop_pic(&self, p: Pic) {
        unsafe {
            let _ = DwmUnregisterThumbnail(p.id);
            if let (Some(v), Some(t)) = (p.page, &self.tree) {
                let _ = t.host.RemoveVisual(&v);
            }
        }
    }
    fn add(&mut self, src: isize, at: Rect, radius: f32) -> Option<Pic> {
        let win = self.win;
        let source = HWND(src as _);
        unsafe {
            let plain = DwmRegisterThumbnail(win, source).ok()?;
            let size = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
            if size.cx <= 0 || size.cy <= 0 {
                let _ = DwmUnregisterThumbnail(plain);
                return None;
            }
            let (w, h) = (size.cx as f32, size.cy as f32);
            let k = (at.w / w).min(at.h / h).min(1.0);
            let q = at.center((w * k).round(), (h * k).round());
            let q = rect(q.x.round(), q.y.round(), q.w, q.h);
            let whole = RECT { left: 0, top: 0, right: size.cx, bottom: size.cy };
            if let (Some(f), Some(t)) = (shared(), self.tree()) {
                const ENABLE_3D: u32 = 0x400_0000;
                let p = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
                    rcDestination: whole,
                    rcSource: whole,
                    opacity: 255,
                    fVisible: true.into(),
                    ..Default::default()
                };
                let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
                if f(win, source, 2, &p, t.dev.as_raw(), &mut v, &mut id).is_ok() && !v.is_null() {
                    let v = IUnknown::from_raw(v);
                    if let Ok(page) = place(t, &v, q, k, (w, h), radius) {
                        let _ = DwmUnregisterThumbnail(plain);
                        return Some(Pic { source: src, at, fills: q, k, id, page: Some(page) });
                    }
                    let _ = DwmUnregisterThumbnail(id);
                }
            }
            let p = Pic { source: src, at, fills: q, k, id: plain, page: None };
            p.put();
            Some(p)
        }
    }
}

impl Pic {
    fn moved(mut self, at: Rect) -> Pic {
        self.fills = self.fills.offset(at.x - self.at.x, at.y - self.at.y);
        self.at = at;
        self.put();
        self
    }
    fn put(&self) {
        let q = self.fills;
        unsafe {
            let _ = match &self.page {
                Some(v) => v.SetTransform2(&Matrix3x2 { M11: self.k, M12: 0.0, M21: 0.0, M22: self.k, M31: q.x, M32: q.y }),
                None => {
                    let to = RECT { left: q.x as i32, top: q.y as i32, right: q.right() as i32, bottom: q.bottom() as i32 };
                    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION, rcDestination: to, fVisible: true.into(), ..Default::default() };
                    DwmUpdateThumbnailProperties(self.id, &p)
                }
            };
        }
    }
}

fn place(t: &Tree, v: &IUnknown, at: Rect, k: f32, size: (f32, f32), radius: f32) -> Result<IDCompositionVisual2> {
    unsafe {
        let v: IDCompositionVisual2 = v.cast()?;
        let clip = t.dev.CreateRectangleClip()?;
        clip.SetLeft2(0.0)?;
        clip.SetTop2(0.0)?;
        clip.SetRight2(size.0)?;
        clip.SetBottom2(size.1)?;
        let q = radius / k;
        clip.SetTopLeftRadiusX2(q)?;
        clip.SetTopLeftRadiusY2(q)?;
        clip.SetTopRightRadiusX2(q)?;
        clip.SetTopRightRadiusY2(q)?;
        clip.SetBottomLeftRadiusX2(q)?;
        clip.SetBottomLeftRadiusY2(q)?;
        clip.SetBottomRightRadiusX2(q)?;
        clip.SetBottomRightRadiusY2(q)?;
        let page = t.dev.CreateVisual()?;
        page.SetTransform2(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: at.x, M32: at.y })?;
        page.SetClip(&clip)?;
        page.AddVisual(&v, false, None)?;
        t.host.AddVisual(&page, false, None)?;
        Ok(page)
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moves_like_the_glass() {
        assert!(eased(0.0).abs() < 1e-3 && (eased(1.0) - 1.0).abs() < 1e-3);
        let (from, to, time) = (0.93, 1.0, 0.14);
        let p = pieces(from, to, time);
        let at = |t: f32| {
            let (start, k) = p.iter().rfind(|p| p.0 <= t).unwrap();
            let u = t - start;
            k[0] + u * (k[1] + u * (k[2] + u * k[3]))
        };
        let mut last = from;
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            let (is, wanted) = ((at(t * time) - from) / (to - from), eased(t));
            assert!((is - wanted).abs() < 0.02, "{t}: {is} instead of {wanted}");
            assert!(at(t * time) >= last - 1e-4, "never back: {t}");
            last = at(t * time);
        }
    }
}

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
    fn new(win: HWND) -> Option<Tree> {
        unsafe {
            (|| -> Result<Tree> {
                let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
                let _target = dev.CreateTargetForHwnd(win, true)?;
                let host = dev.CreateVisual()?;
                _target.SetRoot(&host)?;
                Ok(Tree { dev, host, _target })
            })()
            .ok()
        }
    }
    fn valid(&self) -> bool {
        unsafe {
            match self.dev.cast::<IDCompositionDevice>() {
                Ok(d) => d.CheckDeviceState().is_ok_and(|ok| ok.as_bool()),
                Err(_) => true,
            }
        }
    }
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
    fn commit(&self) -> bool {
        unsafe { self.dev.Commit().is_ok() }
    }
}

pub struct Thumbs {
    win: HWND,
    tree: Option<Tree>,
    shown: Vec<Pic>,
    /// They are on their way out, until then.
    gone: Option<Instant>,
    /// The last list applied on the current tree, including windows DWM refused to register.
    wanted: Vec<(isize, Rect)>,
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

#[derive(Debug, PartialEq)]
enum Recovery {
    /// Committed cleanly, or nothing needed DirectComposition.
    Done,
    /// Device failed on first try: drop it, build a fresh one, and try rounded thumbnails again.
    Rebuild,
    /// Still failing after a rebuild: drop it and fall back to plain DWM thumbnails.
    Plain,
}

fn after_commit(ok: bool, rebuilt: bool) -> Recovery {
    if ok {
        Recovery::Done
    } else if !rebuilt {
        Recovery::Rebuild
    } else {
        Recovery::Plain
    }
}

fn settled(tree_valid: bool, wanted: &[(isize, Rect)], list: &[(isize, Rect)]) -> bool {
    tree_valid && wanted == list
}

impl Thumbs {
    pub fn new(win: isize) -> Thumbs {
        let mut t = Thumbs { win: HWND(win as _), tree: None, shown: vec![], wanted: vec![], gone: None };
        // Takes a moment, which the first Alt+Tab should not have to wait for.
        t.tree();
        t
    }
    /// Whether the composition device, if created, is still valid.
    pub fn healthy(&self) -> bool {
        self.tree.as_ref().is_none_or(Tree::valid)
    }
    fn tree(&mut self) -> Option<&Tree> {
        if !self.healthy() {
            self.tree = None;
        }
        if self.tree.is_none() {
            self.tree = Tree::new(self.win);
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
        self.gone.is_none() && settled(self.healthy(), &self.wanted, list)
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
    /// Drop the composition device so the next preview builds a fresh one after a display or DWM reset.
    pub fn recover(&mut self) {
        self.clear();
        self.tree = None;
    }
    /// Show exactly these windows at these places, in pixels of our window. Each is fitted inside its place.
    /// New ones take `fade` to appear.
    pub fn show(&mut self, list: &[(isize, Rect)], radius: f32, fade: Duration) {
        if self.gone.is_some() {
            self.clear();
        }
        if !self.healthy() {
            self.recover();
        }
        if self.wanted == list {
            return;
        }
        self.apply(list, radius, true, fade);
        let mut rebuilt = false;
        loop {
            let ok = self.tree.as_ref().is_none_or(Tree::commit);
            match after_commit(ok, rebuilt) {
                Recovery::Done => break,
                Recovery::Rebuild => {
                    rebuilt = true;
                    self.recover();
                    self.apply(list, radius, true, fade);
                }
                Recovery::Plain => {
                    self.recover();
                    self.apply(list, radius, false, fade);
                    break;
                }
            }
        }
        self.wanted.clear();
        self.wanted.extend_from_slice(list);
    }
    fn apply(&mut self, list: &[(isize, Rect)], radius: f32, rounded: bool, fade: Duration) {
        let mut old = std::mem::take(&mut self.shown);
        for (source, at) in list {
            // Starting over makes it blink, so one that has only moved is moved. Rounding to whole
            // pixels may have changed its size by one.
            let same = |p: &Pic| p.source == *source && (p.at.w - at.w).abs() < 1.5 && (p.at.h - at.h).abs() < 1.5;
            let pic = match old.iter().position(same) {
                Some(i) => Some(old.remove(i).moved(*at)),
                None => {
                    let pic = self.add(*source, *at, radius, rounded);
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
    }
    /// Whether any of these windows is on show.
    pub fn any(&self, list: &[(isize, Rect)]) -> bool {
        self.shown.iter().any(|p| list.iter().any(|l| l.0 == p.source))
    }
    pub fn clear(&mut self) {
        self.gone = None;
        self.wanted.clear();
        if self.shown.is_empty() {
            if !self.healthy() {
                self.tree = None;
            }
            return;
        }
        for p in std::mem::take(&mut self.shown) {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            t.still();
            if !t.valid() || !t.commit() {
                self.tree = None;
            }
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
    fn add(&mut self, src: isize, at: Rect, radius: f32, rounded: bool) -> Option<Pic> {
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
            if rounded {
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

    #[test]
    fn commit_failure_rebuilds_once_then_falls_back_to_plain() {
        assert_eq!(after_commit(true, false), Recovery::Done);
        assert_eq!(after_commit(true, true), Recovery::Done);
        assert_eq!(after_commit(false, false), Recovery::Rebuild);
        assert_eq!(after_commit(false, true), Recovery::Plain);
    }

    #[test]
    fn settled_list_requires_a_healthy_device_and_matching_targets() {
        let a = [(1, rect(0.0, 0.0, 100.0, 60.0))];
        let b = [(2, rect(0.0, 0.0, 100.0, 60.0))];
        assert!(settled(true, &a, &a));
        assert!(!settled(false, &a, &a), "a lost device must rebuild even for the same list");
        assert!(!settled(true, &a, &b));
        assert!(!settled(true, &[], &a));
    }
}

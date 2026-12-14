//! A composição por pixel do Windows preserva a transparência mesmo quando a
//! superfície OpenGL da janela principal não tem canal alfa.
use super::{scene, Mood, Part, ThemePalette};
use egui::{Context, Pos2, Rect, Vec2, ViewportCommand};
use std::{
    cell::RefCell,
    io::{self, Error},
    mem::size_of,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicU8, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
        Arc,
    },
    time::Instant,
};
use tiny_skia::{FillRule, Paint, PathBuilder, PixmapMut, Transform};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, POINT, RECT, SIZE},
        Graphics::Gdi::*,
        System::SystemServices::SS_NOTIFY,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::*,
        },
    },
};

#[derive(Clone, Copy)]
struct Settings {
    palette: ThemePalette,
    mood: Mood,
    animate: bool,
    size: f32,
    pin: bool,
}

#[derive(Default)]
pub struct Float {
    pub open: bool,
    channel: Option<Sender<Settings>>,
    action: Arc<AtomicU8>,
}
impl Float {
    pub fn suspend(&mut self) {
        self.channel = None;
        self.action = Arc::default();
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        palette: ThemePalette,
        mood: Mood,
        animate: bool,
        size: f32,
        pin: bool,
    ) -> u8 {
        let action = self.action.swap(0, Ordering::Relaxed);
        if action == 2 {
            self.open = false;
        }
        if !self.open {
            self.channel = None;
            return action;
        }
        let settings = Settings {
            palette,
            mood,
            animate,
            size,
            pin,
        };
        if let Some(tx) = &self.channel {
            if tx.send(settings).is_err() {
                self.suspend();
                self.open = false;
            }
        } else {
            let (tx, rx) = mpsc::channel();
            let action = self.action.clone();
            let ctx = ctx.clone();
            self.channel = Some(tx);
            // A janela mantém seu próprio ritmo quando o aplicativo é minimizado.
            std::thread::spawn(move || {
                if let Err(e) = run(settings, rx, |n| {
                    action.store(n, Ordering::Relaxed);
                    if n != 2 {
                        ctx.send_viewport_cmd_to(
                            egui::ViewportId::ROOT,
                            ViewportCommand::Minimized(false),
                        );
                        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, ViewportCommand::Focus);
                    }
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                }) {
                    eprintln!("NEXO: {e}");
                    action.store(2, Ordering::Relaxed);
                    ctx.request_repaint();
                }
            });
        }
        action
    }
}

// Um DIB de 32 bits com linhas de cima para baixo. A seleção antiga é
// restaurada antes de liberar o bitmap. Só a thread da janela usa o DC.
struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    pixels: *mut u8,
    side: i32,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
impl Surface {
    fn new(side: i32) -> io::Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(Error::last_os_error());
            }
            let mut pixels = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            if bitmap.is_null() {
                let e = Error::last_os_error();
                DeleteDC(dc);
                return Err(e);
            }
            let old = SelectObject(dc, bitmap);
            if old.is_null() {
                let e = Error::last_os_error();
                DeleteObject(bitmap);
                DeleteDC(dc);
                return Err(e);
            }
            Ok(Self {
                dc,
                bitmap,
                old,
                pixels: pixels.cast(),
                side,
            })
        }
    }
    fn present(&mut self, hwnd: HWND, s: Settings, time: f32) -> io::Result<()> {
        let side = self.side;
        // Leitura e escrita do bloco são exclusivas até UpdateLayeredWindow.
        let pixels = unsafe {
            std::slice::from_raw_parts_mut(self.pixels, side as usize * side as usize * 4)
        };
        pixels.fill(0);
        let frame = PixmapMut::from_bytes(pixels, side as u32, side as u32).unwrap();
        let frame = RefCell::new(frame);
        let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::splat(side as f32));
        scene(bounds, &s.palette, s.mood, time, |part| {
            let (path, color, width) = match part {
                Part::Disc(c, r, col) => (PathBuilder::from_circle(c.x, c.y, r), col, None),
                Part::Shell(rect, r, col) => (rounded(rect, r), col, None),
                Part::Line([a, b], stroke) => {
                    let mut path = PathBuilder::new();
                    path.move_to(a.x, a.y);
                    path.line_to(b.x, b.y);
                    (path.finish(), stroke.color, Some(stroke.width))
                }
                Part::Jet([a, b, c], col) => {
                    let mut path = PathBuilder::new();
                    path.move_to(a.x, a.y);
                    path.line_to(b.x, b.y);
                    path.line_to(c.x, c.y);
                    path.close();
                    (path.finish(), col, None)
                }
            };
            let Some(path) = path else { return };
            // tiny-skia premultiplica o alfa. O DIB espera os canais na ordem BGRA.
            let mut paint = Paint::default();
            paint.set_color_rgba8(color.b(), color.g(), color.r(), color.a());
            let mut frame = frame.borrow_mut();
            if let Some(width) = width {
                let stroke = tiny_skia::Stroke {
                    width,
                    line_cap: tiny_skia::LineCap::Round,
                    ..Default::default()
                };
                frame.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            } else {
                frame.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        });
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let size = SIZE { cx: side, cy: side };
        let ok = unsafe {
            UpdateLayeredWindow(
                hwnd,
                null_mut(),
                null(),
                &size,
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            )
        };
        if ok == 0 {
            return Err(Error::last_os_error());
        }
        Ok(())
    }
}

fn rounded(rect: Rect, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let (x, y, u, v) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let d = r * 0.447715;
    let mut b = PathBuilder::new();
    b.move_to(x + r, y);
    b.line_to(u - r, y);
    b.cubic_to(u - d, y, u, y + d, u, y + r);
    b.line_to(u, v - r);
    b.cubic_to(u, v - d, u - d, v, u - r, v);
    b.line_to(x + r, v);
    b.cubic_to(x + d, v, x, v - d, x, v - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + d, x + d, y, x + r, y);
    b.close();
    b.finish()
}

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
fn menu(hwnd: HWND, pos: POINT) -> u8 {
    unsafe {
        let popup = CreatePopupMenu();
        if popup.is_null() {
            return 0;
        }
        for (id, title) in [
            (1, w!("Conversa")),
            (3, w!("BESTMIND")),
            (4, w!("Ajustes")),
            (2, w!("Ocultar")),
        ] {
            AppendMenuW(popup, MF_STRING, id, title);
        }
        SetForegroundWindow(hwnd);
        let choice = TrackPopupMenu(
            popup,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pos.x,
            pos.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(popup);
        choice as u8
    }
}
fn run(settings: Settings, rx: Receiver<Settings>, emit: impl Fn(u8)) -> io::Result<()> {
    run_window(
        settings,
        rx,
        emit,
        |_, msg| unsafe { GetMessageW(msg, null_mut(), 0, 0) > 0 },
        menu,
    )
}

fn run_window(
    mut settings: Settings,
    rx: Receiver<Settings>,
    emit: impl Fn(u8),
    mut next: impl FnMut(HWND, &mut MSG) -> bool,
    mut choose: impl FnMut(HWND, POINT) -> u8,
) -> io::Result<()> {
    // Uma janela de ferramenta independente mantém a animação durante a
    // minimização da janela principal. O Windows ignora cliques nos pixels vazios.
    unsafe {
        let mut area = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        let h = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("NEXO"),
            WS_POPUP | SS_NOTIFY,
            area.right - 200,
            area.bottom - 200,
            1,
            1,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        if h.is_null() {
            return Err(Error::last_os_error());
        }
        let _window = Window(h);
        let pixels = |s: Settings| {
            (s.size.clamp(120., 280.) * GetDpiForWindow(h) as f32 / 96.)
                .round()
                .clamp(120., 1400.) as i32
        };
        let level = |pin| if pin { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let mut surface = Surface::new(pixels(settings))?;
        let start = Instant::now();
        surface.present(h, settings, 0.7)?;
        SetWindowPos(
            h,
            level(settings.pin),
            area.right - surface.side - 32,
            area.bottom - surface.side - 32,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        if SetTimer(h, 1, 40, None) == 0 {
            return Err(Error::last_os_error());
        }
        let mut msg = MSG::default();
        let mut press = None;
        while next(h, &mut msg) {
            if msg.hwnd == h {
                match msg.message {
                    WM_TIMER => {
                        let mut changed = false;
                        loop {
                            match rx.try_recv() {
                                Ok(next) => {
                                    if next.pin != settings.pin {
                                        SetWindowPos(
                                            h,
                                            level(next.pin),
                                            0,
                                            0,
                                            0,
                                            0,
                                            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                                        );
                                    }
                                    changed |= next.mood != settings.mood
                                        || next.palette.accent != settings.palette.accent
                                        || next.animate != settings.animate;
                                    settings = next;
                                }
                                Err(TryRecvError::Empty) => break,
                                Err(TryRecvError::Disconnected) => return Ok(()),
                            }
                        }
                        let side = pixels(settings);
                        if side != surface.side {
                            surface = Surface::new(side)?;
                            changed = true;
                        }
                        if changed || settings.animate {
                            surface.present(
                                h,
                                settings,
                                if settings.animate {
                                    start.elapsed().as_secs_f32()
                                } else {
                                    0.7
                                },
                            )?;
                        }
                        continue;
                    }
                    WM_LBUTTONDOWN => {
                        let mut rect = RECT::default();
                        GetWindowRect(h, &mut rect);
                        press = Some((msg.pt, rect, false));
                        SetCapture(h);
                        continue;
                    }
                    WM_MOUSEMOVE => {
                        if let Some((from, rect, moved)) = press.as_mut() {
                            let (dx, dy) = (msg.pt.x - from.x, msg.pt.y - from.y);
                            *moved |= dx.abs() > 3 || dy.abs() > 3;
                            if *moved {
                                SetWindowPos(
                                    h,
                                    null_mut(),
                                    rect.left + dx,
                                    rect.top + dy,
                                    0,
                                    0,
                                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE,
                                );
                            }
                        }
                        continue;
                    }
                    WM_LBUTTONUP => {
                        ReleaseCapture();
                        if matches!(press.take(), Some((_, _, false))) {
                            emit(1);
                        }
                        continue;
                    }
                    WM_RBUTTONUP => {
                        let choice = choose(h, msg.pt);
                        if choice != 0 {
                            emit(choice);
                        }
                        if choice == 2 {
                            break;
                        }
                        continue;
                    }
                    WM_CLOSE => {
                        emit(2);
                        break;
                    }
                    _ => {}
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

#[test]
fn silhueta_preserva_alfa_e_limpa_o_quadro_anterior() {
    // Exercita a mesma composição do Windows sem mostrar a janela de teste.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("NEXO teste"),
            WS_POPUP | SS_NOTIFY,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        )
    };
    assert!(!hwnd.is_null());
    let _window = Window(hwnd);
    for side in [120, 160, 280] {
        let mut surface = Surface::new(side).unwrap();
        let n = side as usize;
        for mood in [
            Mood::Busy,
            Mood::Search,
            Mood::Happy,
            Mood::Ready,
            Mood::Saved,
            Mood::Error,
            Mood::Alert,
            Mood::Rest,
        ] {
            let settings = Settings {
                palette: crate::ui::theme::SciFiTheme::HatchQuantumViolet.palette(),
                mood,
                size: side as f32,
                animate: true,
                pin: true,
            };
            for time in [0.0, 0.7, 2.0, 3.5] {
                // Simula um quadro anterior opaco para detectar resíduos.
                unsafe {
                    surface.pixels.write_bytes(255, n * n * 4);
                }
                surface.present(hwnd, settings, time).unwrap();
                let pixels = unsafe { std::slice::from_raw_parts(surface.pixels, n * n * 4) };
                let alpha = |x: usize, y: usize| pixels[(y * n + x) * 4 + 3];
                for i in 0..n {
                    assert_eq!(
                        [alpha(i, 0), alpha(i, n - 1), alpha(0, i), alpha(n - 1, i)],
                        [0; 4]
                    );
                }
                assert_eq!(alpha(n / 2, n / 2), 255);
                assert_eq!(alpha(n / 3, n / 10), 0);
                assert!(pixels.chunks_exact(4).any(|p| (1..255).contains(&p[3])));
                assert!(pixels
                    .chunks_exact(4)
                    .all(|p| p[..3].iter().all(|c| *c <= p[3])));
            }
        }
    }
}

#[test]
#[ignore = "Exibe uma pequena amostra sobre fundo branco e exige uma sessão gráfica ativa"]
fn composicao_na_area_de_trabalho() {
    use std::time::Duration;
    unsafe {
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let create = |ex, flags| {
            let h = CreateWindowExW(
                ex,
                w!("STATIC"),
                w!("NEXO teste"),
                WS_POPUP | flags,
                320,
                240,
                160,
                160,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!h.is_null());
            Window(h)
        };
        let bg = create(
            style,
            windows_sys::Win32::System::SystemServices::SS_WHITERECT | SS_NOTIFY,
        );
        ShowWindow(bg.0, SW_SHOWNOACTIVATE);
        UpdateWindow(bg.0);
        let bot = create(style | WS_EX_LAYERED, SS_NOTIFY);
        let mut surface = Surface::new(160).unwrap();
        let settings = Settings {
            palette: crate::ui::theme::SciFiTheme::HatchQuantumViolet.palette(),
            mood: Mood::Ready,
            size: 160.,
            animate: false,
            pin: true,
        };
        surface.present(bot.0, settings, 0.7).unwrap();
        SetWindowPos(
            bot.0,
            HWND_TOPMOST,
            320,
            240,
            160,
            160,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        std::thread::sleep(Duration::from_millis(350));
        let mut pt = POINT::default();
        ClientToScreen(bot.0, &mut pt);
        let target = |x, y| {
            WindowFromPoint(POINT {
                x: pt.x + x,
                y: pt.y + y,
            })
        };
        let sample = Surface::new(160).unwrap();
        let screen = GetDC(null_mut());
        let copied = BitBlt(
            sample.dc,
            0,
            0,
            160,
            160,
            screen,
            pt.x,
            pt.y,
            SRCCOPY | CAPTUREBLT,
        );
        ReleaseDC(null_mut(), screen);
        assert_ne!(copied, 0);
        let corner = GetPixel(sample.dc, 4, 4);
        let face = GetPixel(sample.dc, 80, 65);
        println!(
            "Canto {corner:06x}, rosto {face:06x}, fundo {:?}, robô {:?}, alvos {:?} {:?}",
            bg.0,
            bot.0,
            target(4, 4),
            target(80, 65)
        );
        assert_eq!(target(4, 4), bg.0, "O canto precisa deixar o clique passar");
        assert_eq!(target(80, 65), bot.0, "O rosto deve receber o clique");
        assert_eq!(corner, 0xffffff);
        assert_eq!(face, 0x493115);
    }
}

#[test]
#[ignore = "Cria uma janela real e injeta eventos no loop do NEXO"]
fn interacoes_nativas() {
    let (tx, rx) = mpsc::channel();
    let settings = Settings {
        palette: crate::ui::theme::SciFiTheme::SentinelCyberCyan.palette(),
        mood: Mood::Ready,
        animate: true,
        size: 160.,
        pin: true,
    };
    let actions = RefCell::new(Vec::new());
    let mut events = [
        WM_LBUTTONDOWN,
        WM_MOUSEMOVE,
        WM_LBUTTONUP,
        WM_LBUTTONDOWN,
        WM_LBUTTONUP,
        WM_TIMER,
        WM_RBUTTONUP,
        WM_RBUTTONUP,
        WM_RBUTTONUP,
    ]
    .into_iter()
    .enumerate();
    let mut choices = [3, 4, 2].into_iter();
    let mut origin = RECT::default();
    run_window(
        settings,
        rx,
        |n| actions.borrow_mut().push(n),
        |hwnd, msg| {
            let Some((i, message)) = events.next() else {
                return false;
            };
            let mut rect = RECT::default();
            unsafe {
                assert_ne!(GetWindowRect(hwnd, &mut rect), 0);
            }
            if i == 0 {
                origin = rect;
            }
            if i == 3 {
                assert!(
                    actions.borrow().is_empty(),
                    "Arrastar não deve abrir a conversa"
                );
                assert_eq!((rect.left - origin.left, rect.top - origin.top), (-38, -24));
                tx.send(Settings {
                    size: 240.,
                    animate: false,
                    ..settings
                })
                .unwrap();
            }
            if i == 6 {
                assert!(rect.right - rect.left > origin.right - origin.left);
            }
            msg.hwnd = hwnd;
            msg.message = message;
            msg.pt = POINT {
                x: origin.left + if i == 0 { 80 } else { 42 },
                y: origin.top + if i == 0 { 65 } else { 41 },
            };
            true
        },
        |_, _| choices.next().unwrap(),
    )
    .unwrap();
    assert_eq!(actions.into_inner(), [1, 3, 4, 2]);
}

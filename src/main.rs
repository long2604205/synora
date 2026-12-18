#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod appearance;
mod art;
mod backend;
mod desk;
mod files;
#[cfg(windows)]
mod media;
mod metrics;
mod preview;
mod terminal;
mod tree;
use gpui::*;
use gpui_component::Root;
fn main() {
    let _ = std::env::set_current_dir(backend::home());
    std::panic::set_hook(Box::new(|info| {
        eprintln!("{info}\n{}", std::backtrace::Backtrace::force_capture());
        let _ = std::fs::create_dir_all(backend::data_dir());
        let _ = std::fs::write(
            backend::data_dir().join("startup-error.log"),
            format!("{info}\n{}", std::backtrace::Backtrace::force_capture()),
        );
    }));
    Application::new().with_assets(art::Assets).run(|cx| {
        art::setup(cx);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let display = cx
            .primary_display()
            .map(|d| d.bounds().size)
            .unwrap_or(size(px(1440.), px(900.)));
        let minimum = size(
            (display.width - px(36.)).clamp(px(620.), px(780.)),
            (display.height - px(88.)).clamp(px(450.), px(510.)),
        );
        let bounds = Bounds::centered(
            None,
            size(
                (display.width - px(28.)).clamp(minimum.width, px(1360.)),
                (display.height - px(74.)).clamp(minimum.height, px(812.)),
            ),
            cx,
        );
        let mut bar = TitlebarOptions {
            appears_transparent: true,
            ..Default::default()
        };
        bar.title = Some("Synora".into());
        let opt = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(bar),
            is_resizable: true,
            is_movable: true,
            is_minimizable: true,
            window_min_size: Some(minimum),
            app_id: Some("Synora".into()),
            ..Default::default()
        };
        cx.open_window(opt, |window, cx| {
            let app = cx.new(|cx| desk::Desk::new(window, cx));
            cx.new(|cx| Root::new(app, window, cx))
        })
        .expect("Could not create GPUI window");
        cx.activate(true);
    });
}

#[cfg(test)]
mod frame_tests {
    use gpui::synora_frame::{Area::*, *};

    #[test]
    fn win32_all_resize_edges_and_corners() {
        for (x, y, expected) in [
            (0., 0., TopLeft),
            (500., 0., Top),
            (999., 0., TopRight),
            (0., 245., Left),
            (999., 245., Right),
            (1., 699., BottomLeft),
            (500., 699., Bottom),
            (998., 699., BottomRight),
            (-6., 200., Left),
            (1006., 200., Right),
            (500., 705., Bottom),
        ] {
            assert_eq!(hit(x, y, 1000., 700., false), expected);
            assert!(matches!(hit(x, y, 1000., 700., true), Caption | Client));
        }
    }
    #[test]
    fn caption_does_not_overlap_controls() {
        for scale in [1., 1.25, 1.5, 2.] {
            let area = |x: f32, y: f32| {
                hit(
                    (x * scale).round() / scale,
                    (y * scale).round() / scale,
                    1200.,
                    700.,
                    false,
                )
            };
            for x in [17., 55., 90., 155., 210., 265., 315., 1102., 1141., 1180.] {
                assert_eq!(area(x, 16.), Client);
            }
            assert_eq!(area(550., 16.), Caption);
            assert_eq!(area(550., 46.), Client);
        }
    }
}

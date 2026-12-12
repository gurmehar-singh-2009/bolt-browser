use gpui_kit::component::{
    ActiveTheme as _, IconName, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    v_flex,
};
use gpui_kit::*;
use gpui_webview::WebView;

pub struct Example {
    focus_handle: FocusHandle,
    webview: Entity<WebView>,
    address_input: Entity<InputState>,
}

impl Example {
    pub fn new(window: &mut Window, cx: &mut App) -> Entity<Self> {
        let webview = cx.new(|cx| {
            let builder = wry::WebViewBuilder::new();
            #[cfg(any(debug_assertions, feature = "inspector"))]
            let builder = builder.with_devtools(true);

            WebView::build(builder, window, cx).expect("Failed to create WebView")
        });

        // GTK is initialized by `WebView::build`, so the faster pump can start now.
        #[cfg(target_os = "linux")]
        pump_gtk_events(cx);

        let address_input =
            cx.new(|cx| InputState::new(window, cx).default_value("https://gpui-kit.com"));

        let url = address_input.read(cx).value();
        webview.update(cx, |view, _| {
            view.load_url(&url);
        });

        cx.new(|cx| {
            let this = Self {
                focus_handle: cx.focus_handle(),
                webview,
                address_input: address_input.clone(),
            };

            cx.subscribe(
                &address_input,
                |this: &mut Self, input, event: &InputEvent, cx| match event {
                    InputEvent::PressEnter { .. } => {
                        let url = input.read(cx).value();
                        this.webview.update(cx, |view, _| {
                            view.load_url(&url);
                        });
                    }
                    _ => {}
                },
            )
            .detach();

            this
        })
    }

    pub fn hide(&self, _: &mut Window, cx: &mut App) {
        self.webview.update(cx, |webview, _| webview.hide())
    }

    fn go_back(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.webview.update(cx, |webview, _| {
            webview.back().unwrap();
        });
    }

    fn go_forward(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.webview.update(cx, |webview, _| {
            webview.forward().unwrap();
        });
    }
}

/// Drive GTK's main loop (which WebKitGTK paints, scrolls and handles input through) more often
/// than gpui-webview's built-in 16 ms poll, which delays every page frame and input event by up
/// to a frame and makes scrolling stutter. Poll every millisecond while GTK has work, and back
/// off when the page is idle so an idle browser doesn't keep the CPU awake.
#[cfg(target_os = "linux")]
fn pump_gtk_events(cx: &mut App) {
    use std::time::{Duration, Instant};

    const ACTIVE_INTERVAL: Duration = Duration::from_millis(1);
    const IDLE_INTERVAL: Duration = Duration::from_millis(8);
    /// How long to stay on the fast interval after GTK last had events.
    const ACTIVE_GRACE: Duration = Duration::from_millis(250);

    cx.spawn(async move |cx| {
        let mut last_active = Instant::now();
        loop {
            let mut dispatched = false;
            while gtk::events_pending() {
                gtk::main_iteration_do(false);
                dispatched = true;
            }
            let now = Instant::now();
            if dispatched {
                last_active = now;
            }
            let interval = if now.duration_since(last_active) < ACTIVE_GRACE {
                ACTIVE_INTERVAL
            } else {
                IDLE_INTERVAL
            };
            cx.background_executor().timer(interval).await;
        }
    })
    .detach();
}

impl Focusable for Example {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let webview = self.webview.clone();

        v_flex()
            .p_2()
            .gap_3()
            .size_full()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("back")
                            .ghost()
                            .icon(IconName::ChevronLeft)
                            .on_click(cx.listener(Self::go_back)),
                    )
                    .child(
                        Button::new("forward")
                            .ghost()
                            .icon(IconName::ChevronRight)
                            .on_click(cx.listener(Self::go_forward)),
                    )
                    .child(Input::new(&self.address_input))
                    .child(
                        Button::new("more")
                            .ghost()
                            .icon(IconName::Ellipsis)
                            .dropdown_menu({
                                let webview = self.webview.clone();
                                move |menu, _, _| {
                                    let reload = webview.clone();
                                    menu.item(PopupMenuItem::new("Reload").on_click(
                                        move |_, _, cx| {
                                            let _ = reload.read(cx).raw().reload();
                                        },
                                    ))
                                    .separator()
                                    .item(
                                        PopupMenuItem::new("About").on_click(|_, window, cx| {
                                            window.open_dialog(cx, |dialog, _, _| {
                                                dialog.title("About").child(
                                                    "A WebView embedded in a GPUI Kit window.",
                                                )
                                            });
                                        }),
                                    )
                                }
                            }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .border_1()
                    .h(gpui_kit::px(400.))
                    .border_color(cx.theme().border)
                    .child(webview),
            )
    }
}

fn main() {
    // Required this for Windows to render the WebView.
    #[cfg(target_os = "windows")]
    unsafe {
        std::env::set_var("GPUI_DISABLE_DIRECT_COMPOSITION", "true");
    }

    // WebKitGTK embeds only into X11 windows, so use XWayland in a Wayland session.
    #[cfg(target_os = "linux")]
    let app = gpui_kit::platform::linux(WindowingModes::X11);
    #[cfg(not(target_os = "linux"))]
    let app = gpui_kit::application();

    app.with_assets(gpui_kit::assets::Assets).run(move |cx| {
        // This must be called before using any GPUI Component features.
        gpui_kit::init(cx);

        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            Example::new(window, cx)
        })
        .expect("Failed to open window");
    });
}

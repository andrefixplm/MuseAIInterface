use super::*;
use egui::{
    pos2, vec2, Context, Event, FullOutput, Modifiers, OutputCommand, PointerButton, RawInput, Rect,
};

struct TestUi {
    ctx: Context,
    app: MuseNexusApp,
    original_commands: mpsc::UnboundedReceiver<BridgeCommand>,
}

impl TestUi {
    fn new() -> Self {
        let ctx = Context::default();
        ctx.set_pixels_per_point(1.0);
        let (cmd_tx, original_commands) = mpsc::unbounded_channel();
        let (_, evt_rx) = mpsc::unbounded_channel();
        let app = MuseNexusApp::new_with_channels(&ctx, cmd_tx, evt_rx);
        let mut test = Self {
            ctx,
            app,
            original_commands,
        };
        test.frame(Vec::new(), Modifiers::NONE);
        test
    }

    fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) -> FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1366.0, 768.0))),
            events,
            modifiers,
            ..RawInput::default()
        };
        self.ctx.run(input, |ctx| {
            self.app.render_ui(ctx);
        })
    }

    // As coordenadas correspondem aos controles nas capturas de 1366 × 768.
    fn click(&mut self, x: f32, y: f32) -> FullOutput {
        let pos = pos2(x, y);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        self.frame(vec![button(true)], Modifiers::NONE);
        self.frame(vec![button(false)], Modifiers::NONE)
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.frame(vec![event(true)], modifiers);
        self.frame(vec![event(false)], modifiers);
    }

    fn assert_original_channel_empty(&mut self) {
        assert!(matches!(
            self.original_commands.try_recv(),
            Err(mpsc::error::TryRecvError::Empty)
        ));
    }
}

#[test]
fn support_click_emits_only_the_expected_url() {
    let mut test = TestUi::new();
    let output = test.click(1270.0, 29.0);
    assert_eq!(
        output.platform_output.commands,
        vec![OutputCommand::OpenUrl(egui::OpenUrl::new_tab(
            "https://www.buymeacoffee.com/andrefixplm"
        ))]
    );
    test.assert_original_channel_empty();
}

#[test]
fn demo_send_stays_local_and_exit_restores_the_original_draft() {
    let mut test = TestUi::new();
    let draft = "Rascunho sintético da sessão anterior";
    test.app.command_center_ui.composer_text = draft.to_owned();

    test.click(360.0, 455.0);
    assert!(test.app.demo.is_some());
    assert_eq!(test.app.active_tab, ActiveNavTab::CommandCenter);
    assert!(test.app.command_center_ui.composer_text.is_empty());

    let idx = test.app.state.active_thread_idx;
    let before = test.app.state.threads[idx].messages.len();
    let prompt = "Como testar os kits?";
    test.click(600.0, 655.0);
    test.frame(vec![Event::Text(prompt.to_owned())], Modifiers::NONE);
    assert_eq!(test.app.command_center_ui.composer_text, prompt);

    test.key(Key::Enter, Modifiers::NONE);
    let messages = &test.app.state.threads[idx].messages;
    assert_eq!(messages.len(), before + 2);
    assert_eq!(messages[before].role, domain::MessageRole::User);
    assert_eq!(messages[before].content, prompt);
    assert_eq!(messages[before + 1].role, domain::MessageRole::Assistant);
    assert!(messages[before + 1].content.contains("demonstração local"));
    assert!(test.app.command_center_ui.composer_text.is_empty());
    test.assert_original_channel_empty();

    test.click(1267.0, 74.0);
    assert!(test.app.demo.is_none());
    assert_eq!(test.app.active_tab, ActiveNavTab::Home);
    assert_eq!(test.app.command_center_ui.composer_text, draft);
    assert_eq!(test.app.state.threads.len(), 1);
    assert!(test.app.state.threads[0].messages.is_empty());
    test.assert_original_channel_empty();
}

#[test]
fn keyboard_shortcuts_open_the_expected_views_and_palette() {
    let mut test = TestUi::new();
    for (key, tab) in [
        (Key::F1, ActiveNavTab::CommandCenter),
        (Key::F2, ActiveNavTab::SentinelApprovals),
        (Key::F3, ActiveNavTab::CronsAndGoals),
        (Key::F4, ActiveNavTab::ConnectorsMatrix),
        (Key::F5, ActiveNavTab::IdentityAndVm),
        (Key::F6, ActiveNavTab::NotificationsCenter),
    ] {
        test.key(key, Modifiers::NONE);
        assert_eq!(test.app.active_tab, tab, "{key:?}");
    }

    test.key(
        Key::K,
        Modifiers {
            ctrl: true,
            command: true,
            ..Modifiers::NONE
        },
    );
    assert!(test.app.palette_open);
    test.key(Key::Escape, Modifiers::NONE);
    assert!(!test.app.palette_open);

    test.key(Key::F1, Modifiers::NONE);
    test.key(Key::T, Modifiers::ALT);
    assert_eq!(test.app.active_tab, ActiveNavTab::NotificationsCenter);
    test.assert_original_channel_empty();
}

#[test]
fn failed_or_late_acknowledgements_keep_drafts() {
    let mut test = TestUi::new();
    let app = &mut test.app;
    app.command_center_ui.composer_text = "Primeiro rascunho".into();
    app.command_center_ui.pending = Some(app.command_center_ui.composer_text.clone());
    app.finish_submission(bridge::Source::Composer, false);
    assert_eq!(app.command_center_ui.composer_text, "Primeiro rascunho");
    assert!(app.command_center_ui.pending.is_none());
    app.command_center_ui.pending = Some("Primeiro rascunho".into());
    app.command_center_ui.composer_text = "Texto editado durante o envio".into();
    app.finish_submission(bridge::Source::Composer, true);
    assert_eq!(
        app.command_center_ui.composer_text,
        "Texto editado durante o envio"
    );
    app.crons_ui.new_title = "Separar kits".into();
    app.crons_ui.new_schedule = "16:00".into();
    app.crons_ui.pending = Some(("Separar kits".into(), "16:00".into()));
    app.finish_submission(bridge::Source::Schedule, false);
    assert_eq!(
        (&*app.crons_ui.new_title, &*app.crons_ui.new_schedule),
        ("Separar kits", "16:00")
    );
}

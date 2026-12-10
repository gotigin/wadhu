//! wadhu.com — one Makepad scrolling brand SPA (Khaynjo pattern).
//!
//! One Hosting tree: this wasm home + `/privacy` `/terms` `/cancellation`
//! `/about` HTML (presented from `docs/legal/`) + Analytics. Legal is not an
//! in-app route; nav opens those pages with `open_link` so this SPA stays loaded.

pub use makepad_widgets;

use makepad_widgets::*;
use std::collections::HashSet;

mod locale;

#[path = "../../_shared/i18n/site_i18n.rs"]
mod site_i18n;

use site_i18n::{ScriptGroup, SiteLang};

app_main!(App);

include!("ui.rs");

const PUBLIC_HOST: &str = "https://wadhu.com";
const PUBLIC_CONNECT: &str = "https://connect.wadhu.com/";
const LOCAL_CONNECT_PORT: u16 = 3847;

const HOME_PATH: &str = "/";
const PRIVACY_PATH: &str = "/privacy";
const TERMS_PATH: &str = "/terms";
const CANCELLATION_PATH: &str = "/cancellation";
const ABOUT_PATH: &str = "/about";
const ACCOUNT_PATH: &str = "/account";

// Three product cards; stack until there is room for a row.
const CARDS_SIDE_BY_SIDE_FROM: f64 = 960.0;
const MIN_WIDTH: f64 = 320.0;
const MAX_CONTENT: f64 = 1100.0;
const MAX_CONTENT_WIDE: f64 = 1280.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tier {
    Phone,
    Narrow,
    Tablet,
    Desk,
    Wide,
}

impl Tier {
    fn from_size(w: f64, h: f64) -> Self {
        if w < 480.0 {
            Self::Phone
        } else if w < 720.0 {
            Self::Narrow
        } else if w < 1024.0 {
            Self::Tablet
        } else if w >= 1600.0 && h >= 900.0 {
            Self::Wide
        } else {
            Self::Desk
        }
    }

    fn max_content(self) -> f64 {
        if self == Self::Wide {
            MAX_CONTENT_WIDE
        } else {
            MAX_CONTENT
        }
    }

    fn side_pad(self) -> f64 {
        match self {
            Self::Phone => 16.0,
            Self::Narrow => 24.0,
            Self::Tablet => 40.0,
            Self::Desk | Self::Wide => 64.0,
        }
    }

    fn band_pad_v(self) -> f64 {
        match self {
            // Extra top pad so section heads clear the sticky brand+chip bar
            // when scrolled (phone evidence 2026-11-22; PRODUCTS still kissed
            // the chips at 48 — raise once more).
            Self::Phone => 56.0,
            Self::Narrow => 52.0,
            _ => 64.0,
        }
    }
}

const NAV_INLINE_FROM: f64 = 960.0;

#[derive(Script, ScriptHook)]
pub struct App {
    #[live]
    ui: WidgetRef,
    #[rust]
    laid_out: Option<(Tier, i64, i64)>,
    #[rust]
    nav_open: bool,
    /// Language the page shows (`#l=` from lang-nav.js), its packs, and which
    /// widget shows which `locale::EN` key.
    #[rust]
    lang: SiteLang,
    /// Width bound `fit_top_bar` last gave the tagline (logical px).
    #[rust]
    tag_room: f64,
    /// Frames left in which `fit_top_bar` measures again.
    #[rust]
    fit_frames: u16,
    /// Signed-in initials from `#auth=XX` (Makepad home), or None.
    #[rust]
    auth_chip_label: Option<String>,
}

/// Frames `fit_top_bar` keeps measuring after the language or the window
/// changes: widths are known only after a draw, and a script face arrives a
/// few frames after a language switch (it changes the Menu label's width).
const FIT_FRAMES: u16 = 60;


/// Font files that draw a script's copy (crate-relative) — the `Ui*`
/// families in `ui.rs`. Latin languages keep each widget's own family;
/// the coverage test still checks those packs against IBM Plex.
pub fn script_font_files(group: ScriptGroup) -> Vec<&'static str> {
    const PLEX: &str = "resources/fonts/IBMPlexSans-Text.ttf";
    let script = match group {
        ScriptGroup::Latin | ScriptGroup::Cyrillic | ScriptGroup::Greek => None,
        ScriptGroup::Devanagari => Some("resources/fonts/NotoSansDevanagari-Regular.ttf"),
        ScriptGroup::Bengali => Some("resources/fonts/NotoSansBengali-Regular.ttf"),
        ScriptGroup::Gurmukhi => Some("resources/fonts/NotoSansGurmukhi-Regular.ttf"),
        ScriptGroup::Gujarati => Some("resources/fonts/NotoSansGujarati-Regular.ttf"),
        ScriptGroup::Oriya => Some("resources/fonts/NotoSansOriya-Regular.ttf"),
        ScriptGroup::Tamil => Some("resources/fonts/NotoSansTamil-Regular.ttf"),
        ScriptGroup::Telugu => Some("resources/fonts/NotoSansTelugu-Regular.ttf"),
        ScriptGroup::Kannada => Some("resources/fonts/NotoSansKannada-Regular.ttf"),
        ScriptGroup::Malayalam => Some("resources/fonts/NotoSansMalayalam-Regular.ttf"),
        ScriptGroup::Sinhala => Some("resources/fonts/NotoSansSinhala-Regular.ttf"),
        ScriptGroup::Arabic => Some("resources/fonts/NotoSansArabic-Regular.ttf"),
        ScriptGroup::Hebrew => Some("resources/fonts/NotoSansHebrew-Regular.ttf"),
        ScriptGroup::Thaana => Some("resources/fonts/NotoSansThaana-Regular.ttf"),
        ScriptGroup::Tibetan => Some("resources/fonts/NotoSerifTibetan-Regular.ttf"),
        ScriptGroup::OlChiki => Some("resources/fonts/NotoSansOlChiki-Regular.ttf"),
        ScriptGroup::MeeteiMayek => Some("resources/fonts/NotoSansMeeteiMayek-Regular.ttf"),
        ScriptGroup::Thai => Some("resources/fonts/NotoSansThai-Regular.ttf"),
        ScriptGroup::Lao => Some("resources/fonts/NotoSansLao-Regular.ttf"),
        ScriptGroup::Khmer => Some("resources/fonts/NotoSansKhmer-Regular.ttf"),
        ScriptGroup::Myanmar => Some("resources/fonts/NotoSansMyanmar-Regular.ttf"),
        ScriptGroup::Ethiopic => Some("resources/fonts/NotoSansEthiopic-Regular.ttf"),
        ScriptGroup::Armenian => Some("resources/fonts/NotoSansArmenian-Regular.ttf"),
        ScriptGroup::Georgian => Some("resources/fonts/NotoSansGeorgian-Regular.ttf"),
        ScriptGroup::CjkSc => Some("resources/fonts/SiteCJK-SC.otf"),
        ScriptGroup::CjkTc => Some("resources/fonts/SiteCJK-TC.otf"),
        ScriptGroup::CjkJp => Some("resources/fonts/SiteCJK-JP.otf"),
        ScriptGroup::CjkKr => Some("resources/fonts/SiteCJK-KR.otf"),
        ScriptGroup::LatinExt => Some("resources/fonts/NotoSans-Regular.ttf"),
    };
    let mut files = vec![PLEX];
    files.extend(script);
    files
}

/// Makepad language chip → `#lang` (lang-nav.js opens the 115-language picker).
fn open_lang_picker(cx: &mut Cx) {
    #[cfg(target_arch = "wasm32")]
    {
        let mut url = "#lang".to_string();
        if let OsType::Web(page) = cx.os_type() {
            if let Some(lang) = site_i18n::lang_from_hash(&page.hash) {
                url.push_str(&format!("&l={lang}"));
            }
        }
        cx.open_url(&url, OpenUrlInPlace::Yes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = cx;
        log!("language picker is web-only");
    }
}

/// Signed-in Account chip → `#authmenu` (auth-nav.js Account / Sign out menu).
fn open_auth_menu(cx: &mut Cx) {
    #[cfg(target_arch = "wasm32")]
    {
        let mut url = "#authmenu".to_string();
        if let OsType::Web(page) = cx.os_type() {
            if let Some(lang) = site_i18n::lang_from_hash(&page.hash) {
                url.push_str(&format!("&l={lang}"));
            }
            if let Some(label) = auth_label_from_hash(&page.hash) {
                url.push_str("&auth=");
                for c in label.chars() {
                    if c.is_ascii_alphanumeric() {
                        url.push(c);
                    }
                }
            }
        }
        cx.open_url(&url, OpenUrlInPlace::Yes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = cx;
        log!("auth menu is web-only");
    }
}

/// Hash segments (`#l=hi`, `#auth=XX`, `#l=hi&auth=XX`). `auth=` is the
/// signed-in bridge from firebase-init.js (Makepad cannot use web-sys).
fn hash_segments(hash: &str) -> impl Iterator<Item = &str> {
    hash.trim_start_matches('#')
        .split('&')
        .map(str::trim)
        .filter(|p| !p.is_empty())
}

/// Initials / label from `#auth=XX` (set by firebase-init.js).
fn auth_label_from_hash(hash: &str) -> Option<String> {
    for part in hash_segments(hash) {
        let Some(raw) = part
            .strip_prefix("auth=")
            .or_else(|| part.strip_prefix("AUTH="))
        else {
            continue;
        };
        let label = percent_decode(raw);
        let label = label.trim().to_string();
        if !label.is_empty() {
            return Some(label);
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h = |c: u8| -> Option<u8> {
                match c {
                    b'0'..=b'9' => Some(c - b'0'),
                    b'a'..=b'f' => Some(c - b'a' + 10),
                    b'A'..=b'F' => Some(c - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(a), Some(b)) = (h(bytes[i + 1]), h(bytes[i + 2])) {
                out.push((a << 4) | b);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn read_auth_chip_label(cx: &Cx) -> Option<String> {
    let OsType::Web(page) = cx.os_type() else {
        return None;
    };
    auth_label_from_hash(&page.hash)
}


fn open_site(cx: &mut Cx, url: &str) {
    // Same-tab for wadhu.com paths (home SPA + legal HTML) — matches gotigin.com.
    #[cfg(target_arch = "wasm32")]
    {
        cx.open_url(url, OpenUrlInPlace::Yes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        open_external(cx, url);
    }
}

fn open_external(cx: &mut Cx, url: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        cx.open_url(url, OpenUrlInPlace::No);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = cx;
        #[cfg(target_os = "windows")]
        let spawned = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
        #[cfg(target_os = "macos")]
        let spawned = std::process::Command::new("open").arg(url).spawn();
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let spawned = std::process::Command::new("xdg-open").arg(url).spawn();
        if let Err(err) = spawned {
            log!("could not open {url}: {err}");
        }
    }
}

impl App {
    /// Site copy for `key` in the language the page shows.
    fn tr(&self, key: &str) -> String {
        self.lang.text(key, locale::en(key))
    }

    /// Language named by the URL hash (`#l=hi`, written by lang-nav.js), or
    /// `SITE_LANG=hi` for a native preview.
    fn hash_lang(cx: &Cx) -> Option<&'static str> {
        if let OsType::Web(page) = cx.os_type() {
            return site_i18n::lang_from_hash(&page.hash);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::env::var("SITE_LANG")
                .ok()
                .and_then(|c| site_i18n::language_by_code(&c))
                .map(|l| l.code)
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }

    /// Widgets painted from code (Menu/Close, the language code chip). The
    /// walker must not key them — their text changes at run time.
    fn code_skip(&self, cx: &mut Cx) -> HashSet<WidgetUid> {
        let mut skip = HashSet::new();
        for path in [ids!(nav_toggle), ids!(nav_lang), ids!(nav_account)] {
            skip.insert(self.ui.widget(cx, path).widget_uid());
        }
        skip
    }

    /// Account chip: "Account" while signed out. While signed in, hide this
    /// chip — auth-nav.js draws the profile avatar alone (no initials next to
    /// the photo). `#auth=XX` still marks the session for hash bridges.
    fn paint_nav_login(&mut self, cx: &mut Cx) {
        let next = read_auth_chip_label(cx);
        let changed = next != self.auth_chip_label;
        self.auth_chip_label = next.clone();
        let signed_in = next.is_some();
        self.ui.button(cx, ids!(nav_account)).set_visible(cx, !signed_in);
        if !signed_in {
            self.ui
                .button(cx, ids!(nav_account))
                .set_text(cx, &self.tr("account"));
        }
        if changed {
            // Chip shown/hidden: the bar measures and lays out again.
            self.laid_out = None;
            self.apply_responsive(cx);
            self.ui.redraw(cx);
        }
    }

    fn paint_nav_toggle(&mut self, cx: &mut Cx) {
        let label = if self.nav_open {
            self.tr("close")
        } else {
            self.tr("menu")
        };
        self.ui.button(cx, ids!(nav_toggle)).set_text(cx, &label);
    }

    /// Top-bar language chip shows the language in use (`HI`, `UR`, `EN`).
    fn paint_lang_chip(&mut self, cx: &mut Cx) {
        let code = if self.lang.wanted.is_empty() {
            "en".to_string()
        } else {
            self.lang.wanted.clone()
        };
        self.ui
            .button(cx, ids!(nav_lang))
            .set_text(cx, &code.to_uppercase());
    }

    /// Startup / hashchange: follow the picker's choice.
    fn sync_lang(&mut self, cx: &mut Cx) {
        let want = Self::hash_lang(cx).unwrap_or("en");
        if self.lang.last_hash_lang.as_deref() == Some(want) {
            return;
        }
        self.lang.last_hash_lang = Some(want.to_string());
        if let Some(table) = self.lang.want(want) {
            self.fetch_pack(cx, table);
        } else {
            self.apply_lang(cx);
        }
        self.paint_lang_chip(cx);
    }

    /// `/i18n/<code>.tsv` next to the wasm (staged from `translations/`);
    /// native reads the crate's file.
    fn fetch_pack(&mut self, cx: &mut Cx, table: String) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("translations")
                .join(format!("{table}.tsv"));
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    self.lang.insert_pack(&table, &text);
                    self.apply_lang(cx);
                }
                Err(err) => log!("wadhu-site: {}: {err}", path.display()),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let id = LiveId::unique();
            cx.http_request(
                id,
                HttpRequest::new(site_i18n::pack_web_path(&table), HttpMethod::GET),
            );
            self.lang.set_pending(id, table);
        }
    }

    fn handle_lang_responses(&mut self, cx: &mut Cx, responses: &NetworkResponsesEvent) {
        for response in responses {
            let (request_id, body) = match response {
                NetworkResponse::HttpResponse { request_id, response } => (
                    *request_id,
                    (200..300)
                        .contains(&response.status_code)
                        .then(|| response.body.clone())
                        .flatten(),
                ),
                NetworkResponse::HttpError { request_id, .. } => (*request_id, None),
                _ => continue,
            };
            if self.lang.take_response(request_id, body.as_deref()) {
                self.apply_lang(cx);
            }
        }
    }

    /// Show the wanted language everywhere once its pack is here.
    fn apply_lang(&mut self, cx: &mut Cx) {
        let lang = self.lang.wanted.clone();
        if lang.is_empty() || !self.lang.has_pack(&lang) {
            return;
        }
        let font = site_i18n::script_family(cx, &self.ui, site_i18n::script_group(&lang));
        let rtl = site_i18n::is_rtl(&lang);
        let skip = self.code_skip(cx);
        let ui = self.ui.clone();
        self.lang
            .apply(cx, &ui, &lang, &locale::key_for, &locale::en, font.as_ref(), &skip);
        let toggle = self.ui.widget(cx, ids!(nav_toggle));
        self.lang.style_widget(&toggle, font.as_ref(), rtl);
        self.paint_nav_toggle(cx);
        self.paint_lang_chip(cx);
        self.paint_nav_login(cx);
        // The row of product names follows the page's side, like the copy
        // around it, in a right-to-left language (as on gotigin.com).
        if let Some(mut row) = self.ui.view(cx, ids!(product_names)).borrow_mut() {
            row.layout.align.x = if rtl { 1.0 } else { 0.0 };
        }
        self.ui
            .window(cx, ids!(main_window))
            .set_title(cx, &self.tr("window_title"));
        self.refit_top_bar(cx);
        self.ui.redraw(cx);
    }

    /// Measure the top bar again on the next frames (`fit_top_bar`).
    fn refit_top_bar(&mut self, cx: &mut Cx) {
        self.fit_frames = FIT_FRAMES;
        cx.new_next_frame();
    }

    /// Keep the tagline under "Wadhu" inside the room the top bar leaves it:
    /// the bar's width less the Menu button (or, with the chips inline, less
    /// nothing but the gap). A long translated tagline (hy, el, bg, ky, qu,
    /// rw, ml, ta) otherwise widened the brand lockup and pushed Menu past
    /// the right edge. When it is wider than that room it gets exactly that
    /// width and wraps to a second line (`brand_tag`, two lines at most).
    fn fit_top_bar(&mut self, cx: &mut Cx) {
        if self.fit_frames == 0 {
            return;
        }
        self.fit_frames -= 1;
        let chrome = self.ui.view(cx, ids!(top_chrome));
        let bar = chrome.area().rect(cx);
        let spacing = chrome.borrow().map_or(0.0, |v| v.layout.spacing);
        let lockup_x = self.ui.widget(cx, ids!(brand_lockup)).area().rect(cx).pos.x;
        let toggle = self.ui.widget(cx, ids!(nav_toggle));
        // Spacer then Menu, each after a gap; with the chips inline only the
        // spacer's gap is left in this row.
        let reserved = if toggle.visible() {
            toggle.area().rect(cx).size.x + 2.0 * spacing
        } else {
            spacing
        };
        let room = (bar.pos.x + bar.size.x - reserved - lockup_x).floor();
        let tag = self.ui.label(cx, ids!(brand_tag));
        let need = tag
            .borrow()
            .map_or(0.0, |t| site_i18n::text_width(cx, &t.draw_text, &t.text()));
        // 0 = its own width (`Fit`).
        let width = if bar.size.x >= 1.0 && room >= 1.0 && need > room {
            room
        } else {
            0.0
        };
        if (width - self.tag_room).abs() >= 1.0 {
            self.tag_room = width;
            if let Some(mut t) = tag.borrow_mut() {
                t.walk.width = if width > 0.0 {
                    Size::Fixed(width)
                } else {
                    Size::fit()
                };
            }
            // Lays the top bar out again with the new width.
            tag.redraw(cx);
        }
        if self.fit_frames > 0 {
            cx.new_next_frame();
        }
    }

    fn site_url(cx: &Cx, path: &str) -> String {
        if matches!(cx.os_type(), OsType::Web(_)) {
            path.to_string()
        } else {
            format!("{PUBLIC_HOST}{path}")
        }
    }

    fn connect_url(cx: &Cx) -> String {
        if let OsType::Web(page) = cx.os_type() {
            if page.hostname == "127.0.0.1" || page.hostname == "localhost" {
                return format!(
                    "{}//{}:{LOCAL_CONNECT_PORT}/onboard",
                    page.protocol, page.hostname
                );
            }
        }
        format!("{PUBLIC_CONNECT}onboard")
    }

    fn apply_responsive(&mut self, cx: &mut Cx) {
        let size = self.ui.window(cx, ids!(main_window)).get_inner_size(cx);
        if size.x < 1.0 || size.y < 1.0 {
            return;
        }
        let layout_w = size.x.max(MIN_WIDTH);
        let tier = Tier::from_size(layout_w, size.y);
        let key = (tier, layout_w.round() as i64, size.y.round() as i64);
        if self.laid_out == Some(key) {
            return;
        }
        self.laid_out = Some(key);
        self.refit_top_bar(cx);

        let min_side = tier.side_pad();
        let side = min_side.max((layout_w - tier.max_content()) / 2.0);
        let pad_v = tier.band_pad_v();
        let band_pad = Inset {
            left: side,
            right: side,
            top: pad_v,
            bottom: pad_v,
        };

        for path in [
            ids!(hero),
            ids!(what),
            ids!(products),
            ids!(reuse),
            ids!(about),
            ids!(closing),
        ] {
            if let Some(mut view) = self.ui.view(cx, path).borrow_mut() {
                view.layout.padding = band_pad;
            }
        }
        let nav_inline = layout_w >= NAV_INLINE_FROM;
        if nav_inline {
            self.nav_open = false;
        }
        if let Some(mut bar) = self.ui.view(cx, ids!(top)).borrow_mut() {
            let pad = if tier == Tier::Phone { 12.0 } else { 24.0 };
            bar.layout.padding = Inset {
                left: pad,
                right: pad,
                top: 12.0,
                bottom: 12.0,
            };
            bar.layout.flow = if nav_inline { Flow::right() } else { Flow::Down };
            bar.layout.spacing = if nav_inline { 10.0 } else { 8.0 };
        }
        if let Some(mut chrome) = self.ui.view(cx, ids!(top_chrome)).borrow_mut() {
            chrome.walk.width = Size::fill();
        }
        self.ui
            .button(cx, ids!(nav_toggle))
            .set_visible(cx, !nav_inline);
        self.paint_nav_toggle(cx);
        let show_nav = nav_inline || self.nav_open;
        self.ui.view(cx, ids!(topnav)).set_visible(cx, show_nav);
        if let Some(mut nav) = self.ui.view(cx, ids!(topnav)).borrow_mut() {
            nav.layout.flow = if nav_inline {
                Flow::right()
            } else {
                Flow::Down
            };
            nav.walk.width = if nav_inline {
                Size::fit()
            } else {
                Size::fill()
            };
            nav.layout.align.x = if nav_inline { 1.0 } else { 0.0 };
        }

        if let Some(mut cards) = self.ui.view(cx, ids!(cards)).borrow_mut() {
            cards.layout.flow = if layout_w >= CARDS_SIDE_BY_SIDE_FROM {
                Flow::right()
            } else {
                Flow::Down
            };
        }

        // Type steps down with the window: a 48 px headline takes three
        // lines of a phone.
        let (title_px, lede_px) = match tier {
            Tier::Phone => (30.0, 17.0),
            Tier::Narrow => (36.0, 18.0),
            Tier::Tablet => (42.0, 19.0),
            Tier::Desk | Tier::Wide => (48.0, 19.0),
        };
        for id in [
            ids!(hero_title),
            ids!(what_title),
            ids!(reuse_title),
            ids!(products_title),
            ids!(about_title),
            ids!(closing_title),
        ] {
            Self::set_md_size(cx, &self.ui, id, title_px);
        }
        for id in [ids!(hero_lede), ids!(what_lede), ids!(products_lede)] {
            Self::set_md_size(cx, &self.ui, id, lede_px);
        }
    }

    fn set_md_size(cx: &mut Cx, ui: &WidgetRef, id: &[LiveId], size: f64) {
        if let Some(mut md) = ui.markdown(cx, id).borrow_mut() {
            let px = size as f32;
            md.font_size = px;
            md.text_style_normal.font_size = px;
            md.text_style_bold.font_size = px;
            md.draw_text.text_style.font_size = px;
            md.redraw(cx);
        }
    }
}

impl MatchEvent for App {
    fn handle_startup(&mut self, cx: &mut Cx) {
        self.ui
            .window(cx, ids!(main_window))
            .set_title(cx, &self.tr("window_title"));
        self.apply_responsive(cx);
        self.paint_nav_login(cx);
        // `#l=<code>` from lang-nav.js (or SITE_LANG natively): fetch that pack.
        self.sync_lang(cx);
    }

    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.button(cx, ids!(nav_toggle)).clicked(actions) {
            self.nav_open = !self.nav_open;
            self.laid_out = None;
            self.apply_responsive(cx);
            return;
        }

        if self
            .ui
            .view(cx, ids!(brand_home))
            .finger_up(actions)
            .is_some_and(|e| e.was_tap())
        {
            open_site(cx, &Self::site_url(cx, HOME_PATH));
        }

        let mut close_nav = false;
        let privacy = self.ui.button(cx, ids!(nav_privacy)).clicked(actions)
            || self.ui.button(cx, ids!(cta_privacy_foot)).clicked(actions);
        if privacy {
            close_nav = true;
            open_site(cx, &Self::site_url(cx, PRIVACY_PATH));
        }

        if self.ui.button(cx, ids!(nav_terms)).clicked(actions) {
            close_nav = true;
            open_site(cx, &Self::site_url(cx, TERMS_PATH));
        }

        if self.ui.button(cx, ids!(nav_cancellation)).clicked(actions)
            || self.ui.button(cx, ids!(cta_cancellation)).clicked(actions)
        {
            close_nav = true;
            open_site(cx, &Self::site_url(cx, CANCELLATION_PATH));
        }

        if self.ui.button(cx, ids!(nav_about)).clicked(actions) {
            close_nav = true;
            open_site(cx, &Self::site_url(cx, ABOUT_PATH));
        }

        if self.ui.button(cx, ids!(nav_account)).clicked(actions) {
            close_nav = true;
            if self.auth_chip_label.is_some() {
                open_auth_menu(cx);
            } else {
                open_site(cx, &Self::site_url(cx, ACCOUNT_PATH));
            }
        }
        // Language chip: shows the code (`EN`, `HI`, `UR`) and opens the HTML
        // 115-language picker via `#lang` (lang-nav.js on the wasm shell).
        if self.ui.button(cx, ids!(open_nav_github)).clicked(actions) {
            open_external(cx, "https://github.com/gotigin/wadhu");
        }
        if self.ui.button(cx, ids!(nav_lang)).clicked(actions) {
            close_nav = true;
            open_lang_picker(cx);
        }

        if self.ui.button(cx, ids!(open_connect)).clicked(actions) {
            open_external(cx, &Self::connect_url(cx));
        }

        if close_nav && self.nav_open {
            self.nav_open = false;
            self.laid_out = None;
            self.apply_responsive(cx);
        }
    }
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        crate::makepad_widgets::script_mod(vm);
        self::script_mod(vm)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        if let Event::NetworkResponses(responses) = event {
            self.handle_lang_responses(cx, responses);
        }
        self.match_event(cx, event);
        self.ui.handle_event(cx, event, &mut Scope::empty());
        match event {
            Event::Startup => {
                self.apply_responsive(cx);
                self.paint_nav_login(cx);
            }
            Event::WindowGeomChange(_) => self.apply_responsive(cx),
            // hashchange (`#l=`, `#lang`) arrives as Signal on web.
            Event::Signal => {
                self.sync_lang(cx);
                self.paint_nav_login(cx);
            }
            // Measure what the last draw placed. Not on Draw itself: a redraw
            // asked for while the frame is being drawn is dropped.
            Event::NextFrame(_) => self.fit_top_bar(cx),
            _ => {}
        }
    }
}

// wadhu.com — one scrolling Makepad brand SPA (Khaynjo pattern).
// Wadhu = Memon *more* — Tools · Apps · More. Reusable tools, utils, and apps.
// Trademark: Gotigin. Company: GOTIGIN SOFTWARE & HARDWARE PRIVATE LIMITED.
// Products under the brand: SMS Gateway, SMS Relay, Wadhu Connect.
// Privacy/Terms/About are pages of the same Hosting tree (HTML), not in-app routes.
script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let Night = #x0d0b3a
    let Indigo = #x161252
    let Navy = #x0b1f63
    let Cyan = #x00c8fc
    let Lime = #xadfb15
    let Ink = #xfcfbfb
    let Muted = #x9fb4d0
    let Select = #x24407aff

    mod.widgets.Label.draw_text.sdf_luma_bias = 0.0
    mod.widgets.Button.draw_text.sdf_luma_bias = 0.0
    mod.widgets.Markdown.draw_text.sdf_luma_bias = 0.0
    mod.widgets.Markdown.selectable = true
    mod.widgets.Markdown.draw_selection.color = Select
    mod.widgets.TextFlow.draw_selection.color = Select

    let Eyebrow = Markdown{
        selectable: true
        height: Fit
        width: Fill
        padding: 0.
        paragraph_spacing: 0.
        pre_code_spacing: 0.
        font_color: Lime
        font_size: 13.
        text_style_normal: theme.font_bold{font_size: 13. line_spacing: 1.3}
        text_style_bold: theme.font_bold{font_size: 13. line_spacing: 1.3}
        draw_text +: { color: Lime text_style: theme.font_bold{font_size: 13. line_spacing: 1.3} }
        draw_selection +: { color: Select }
        draw_block +: { selection_color: Select }
    }
    let Headline = Markdown{
        selectable: true
        height: Fit
        width: Fill
        padding: 0.
        paragraph_spacing: 0.
        pre_code_spacing: 0.
        font_color: Ink
        font_size: 48.
        text_style_normal: theme.font_bold{font_size: 48. line_spacing: 1.05}
        text_style_bold: theme.font_bold{font_size: 48. line_spacing: 1.05}
        draw_text +: { color: Ink text_style: theme.font_bold{font_size: 48. line_spacing: 1.05} }
        draw_selection +: { color: Select }
        draw_block +: { selection_color: Select }
    }
    let Lede = Markdown{
        selectable: true
        height: Fit
        width: Fill
        padding: 0.
        paragraph_spacing: 0.
        pre_code_spacing: 0.
        font_color: Muted
        font_size: 19.
        text_style_normal: theme.font_regular{font_size: 19. line_spacing: 1.45}
        text_style_bold: theme.font_bold{font_size: 19. line_spacing: 1.45}
        draw_text +: { color: Muted text_style: theme.font_regular{font_size: 19. line_spacing: 1.45} }
        draw_selection +: { color: Select }
        draw_block +: { selection_color: Select }
    }
    let Body = Markdown{
        selectable: true
        height: Fit
        width: Fill
        padding: 0.
        paragraph_spacing: 0.
        pre_code_spacing: 0.
        font_color: Muted
        // Normal body ~15.5 — align with Khaynjo/Moklanjo (phone pass 2026-11-22).
        font_size: 15.5
        text_style_normal: theme.font_regular{font_size: 15.5 line_spacing: 1.45}
        text_style_bold: theme.font_bold{font_size: 15.5 line_spacing: 1.45}
        draw_text +: { color: Muted text_style: theme.font_regular{font_size: 15.5 line_spacing: 1.45} }
        draw_selection +: { color: Select }
        draw_block +: { selection_color: Select }
    }
    let CardTitle = Markdown{
        selectable: true
        height: Fit
        width: Fill
        padding: 0.
        paragraph_spacing: 0.
        pre_code_spacing: 0.
        font_color: Cyan
        font_size: 22.
        text_style_normal: theme.font_bold{font_size: 22. line_spacing: 1.25}
        text_style_bold: theme.font_bold{font_size: 22. line_spacing: 1.25}
        draw_text +: { color: Cyan text_style: theme.font_bold{font_size: 22. line_spacing: 1.25} }
        draw_selection +: { color: Select }
        draw_block +: { selection_color: Select }
    }
    let LinkBtn = Button{
        width: Fit height: Fit
        padding: Inset{left: 18. right: 18. top: 16. bottom: 16.}
        text: "Open"
        draw_bg +: { color: Cyan }
        draw_text +: { color: Night text_style: theme.font_bold{font_size: 14.} }
    }
    // ≥44 px tall: a finger-sized target on every tier.
    let GhostBtn = Button{
        width: Fit height: Fit
        padding: Inset{left: 14. right: 14. top: 16. bottom: 16.}
        draw_bg +: { color: Indigo }
        draw_text +: { color: Ink text_style: theme.font_bold{font_size: 13.} }
    }
    // Top-bar chip for windows from 480 px up. ≥44 px tall.
    let NavBtn = Button{
        width: Fit height: Fit
        padding: Inset{left: 12. right: 12. top: 16. bottom: 16.}
        draw_bg +: { color: Indigo }
        draw_text +: { color: Ink text_style: theme.font_bold{font_size: 13.} }
    }
    // Phone top bar: four equal tabs share the row, so the bar is one row
    // at any phone width (Fit chips wrapped "Account" under the rest at 360).
    let TabBtn = Button{
        width: Fill height: Fit
        padding: Inset{left: 2. right: 2. top: 16. bottom: 16.}
        draw_bg +: { color: Indigo }
        draw_text +: { color: Ink text_style: theme.font_bold{font_size: 13.} }
    }
    // One unbreakable piece of a title. A row of these wraps between
    // pieces, so a product name never splits and no line starts with "·".
    let CardTitlePiece = Markdown{
        selectable: true
        height: Fit
        width: Fit
        padding: 0.
        paragraph_spacing: 0.
        pre_code_spacing: 0.
        font_color: Cyan
        font_size: 22.
        text_style_normal: theme.font_bold{font_size: 22. line_spacing: 1.25}
        text_style_bold: theme.font_bold{font_size: 22. line_spacing: 1.25}
        draw_text +: { color: Cyan text_style: theme.font_bold{font_size: 22. line_spacing: 1.25} }
        draw_selection +: { color: Select }
        draw_block +: { selection_color: Select }
    }
    let PieceRow = View{
        width: Fill height: Fit
        flow: Right{wrap: true}
        spacing: 8.
        wrap_spacing: 2.
    }
    let Band = SolidView{
        width: Fill height: Fit
        padding: Inset{left: 64. right: 64. top: 64. bottom: 64.}
        draw_bg +: { color: Night }
        flow: Down
        spacing: 18.
    }
    let BandAlt = SolidView{
        width: Fill height: Fit
        padding: Inset{left: 64. right: 64. top: 64. bottom: 64.}
        draw_bg +: { color: Navy }
        flow: Down
        spacing: 18.
    }
    let Panel = RoundedView{
        width: Fill height: Fit
        padding: Inset{left: 24. right: 24. top: 22. bottom: 22.}
        draw_bg +: { color: Indigo }
        flow: Down
        spacing: 12.
    }


    // Script faces for translated copy (sites/_shared/i18n/site_i18n.rs).
    // One family per script: the Latin UI face, then that script's Noto face.
    // Only the hidden prototypes below use them, so a family (and its files)
    // loads only when a visitor picks a language in that script; the walker
    // gives keyed widgets the family and restores their own for Latin.
    let UiCyrillic = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
    }
    let UiGreek = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
    }
    let UiDevanagari = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansDevanagari-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiBengali = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansBengali-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiGurmukhi = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansGurmukhi-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiGujarati = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansGujarati-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiOriya = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansOriya-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiTamil = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansTamil-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiTelugu = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansTelugu-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiKannada = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansKannada-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiMalayalam = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansMalayalam-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiSinhala = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansSinhala-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiArabic = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansArabic-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiHebrew = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansHebrew-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiThaana = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansThaana-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiTibetan = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSerifTibetan-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiOlChiki = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansOlChiki-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiMeetei = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansMeeteiMayek-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiThai = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansThai-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiLao = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansLao-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiKhmer = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansKhmer-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiMyanmar = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansMyanmar-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiEthiopic = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansEthiopic-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiArmenian = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansArmenian-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiGeorgian = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSansGeorgian-Regular.ttf") asc: 0.0 desc: 0.0}
    }
    let UiCjkSc = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/SiteCJK-SC.otf") asc: 0.0 desc: 0.0}
    }
    let UiCjkTc = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/SiteCJK-TC.otf") asc: 0.0 desc: 0.0}
    }
    let UiCjkJp = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/SiteCJK-JP.otf") asc: 0.0 desc: 0.0}
    }
    let UiCjkKr = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/SiteCJK-KR.otf") asc: 0.0 desc: 0.0}
    }
    let UiLatinExt = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/IBMPlexSans-Text.ttf") asc: -0.1 desc: 0.0}
        script := FontMember{res: crate_resource("self:resources/fonts/NotoSans-Regular.ttf") asc: 0.0 desc: 0.0}
    }

    startup() do #(App::script_component(vm)){
        ui: Root{
            main_window := Window{
                window.title: "Wadhu — Tools · Apps · More"
                window.inner_size: vec2(1280, 800)
                pass.clear_color: Night
                body +: {
                    width: Fill
                    height: Fill
                    flow: Down
                    shell := SolidView{
                        width: Fill height: Fill
                        draw_bg +: { color: Night }
                        flow: Down
                        // Phone: [mark · Menu]. Desk: [mark ····· chips] on one row.
                        top := SolidView{
                            width: Fill height: Fit
                            padding: Inset{left: 24. right: 24. top: 12. bottom: 12.}
                            draw_bg +: { color: Navy }
                            flow: Down
                            spacing: 8.
                            align: Align{y: 0.5}
                            top_chrome := View{
                                width: Fill height: Fit
                                flow: Right
                                spacing: 10.
                                align: Align{y: 0.5}
                                brand_home := View{
                                    width: Fit height: Fit
                                    flow: Right
                                    spacing: 10.
                                    align: Align{y: 0.5}
                                    cursor: MouseCursor.Hand
                                    brand_icon := Image{
                                        width: 40 height: 40
                                        fit: ImageFit.Stretch
                                        src: crate_resource("self:resources/media/wadhu-brand-logo.webp")
                                    }
                                    brand_lockup := View{
                                        width: Fit height: Fit
                                        flow: Down
                                        spacing: 1.
                                        align: Align{x: 0.0 y: 0.5}
                                        brand_name := Label{
                                            width: Fit
                                            text: "Wadhu"
                                            draw_text +: {
                                                color: Lime
                                                text_style: theme.font_bold{font_size: 14.}
                                            }
                                        }
                                        // App::fit_top_bar fixes its width to the
                                        // room left of Menu when it is wider: a long
                                        // translation wraps instead of pushing Menu off.
                                        brand_tag := Label{
                                            width: Fit
                                            max_lines: 2
                                            text_overflow: Ellipsis
                                            text: "Tools · Apps · More"
                                            draw_text +: {
                                                color: Muted
                                                text_style: theme.font_bold{font_size: 10.}
                                            }
                                        }
                                    }
                                }
                                top_spacer := View{ width: Fill height: 1. }
                                nav_toggle := NavBtn{ text: "Menu" }
                            }
                            topnav := View{
                                visible: false
                                width: Fill height: Fit
                                flow: Down
                                spacing: 8.
                                wrap_spacing: 8.
                                align: Align{y: 0.5}
                                nav_privacy := NavBtn{ text: "Privacy" }
                                nav_terms := NavBtn{ text: "Terms" }
                                nav_cancellation := NavBtn{ text: "Cancellation" }
                                nav_about := NavBtn{ text: "About" }
                                nav_account := NavBtn{ text: "Account" }
                                go_github := View{
                                    width: 44 height: 44
                                    flow: Overlay
                                    align: Align{x: 0.5 y: 0.5}
                                    View{
                                        width: Fill height: Fill
                                        flow: Down
                                        align: Align{x: 0.5 y: 0.5}
                                        Image{
                                            width: 18 height: 18
                                            fit: ImageFit.Stretch
                                            src: crate_resource("self:resources/media/github-mark.webp")
                                        }
                                    }
                                    open_nav_github := Button{
                                        width: Fill height: Fill
                                        text: ""
                                        draw_bg +: { color: #x00000000 }
                                    }
                                }
                                nav_lang := NavBtn{ text: "EN" }
                            }
                        }
                        // One scrolling SPA (Khaynjo). Legal pages are separate HTML
                        // in the same Hosting tree — opened via open_link.
                        page := ScrollYView{
                            width: Fill
                            height: Fill
                            flow: Down
                            selection_root: true
                            select_from_gaps: true

                            hero := Band{
                                hero_tag := View{
                                    width: Fill height: Fit
                                    Eyebrow{ body: "WADHU · BY GOTIGIN" }
                                }
                                hero_title := Headline{ body: "Wadhu means more." }
                                hero_lede := Lede{ body: "Reusable tools, utils, and apps — Tools · Apps · More." }
                            }

                            what := BandAlt{
                                Eyebrow{ body: "THE BRAND" }
                                what_title := Headline{ body: "Tools, utils, and apps." }
                                what_lede := Lede{ body: "Written once, so other Gotigin products and anyone else can take exactly the piece they need." }
                                Body{ body: "Libraries, small programs, and services live here. Each part stands on its own." }
                            }

                            reuse := Band{
                                Eyebrow{ body: "REUSE" }
                                reuse_title := Headline{ body: "Take one piece." }
                                Body{ body: "A crate is a library. An app is a program you run beside your own. A site is a page you visit. One part changing never forces a sibling to change." }
                            }

                            products := BandAlt{
                                Eyebrow{ body: "PRODUCTS" }
                                products_title := Headline{ body: "Under the Wadhu brand" }
                                products_lede := Lede{ body: "Products that ship under this brand." }
                                cards := View{
                                    width: Fill height: Fit
                                    flow: Right
                                    spacing: 18.
                                    sms := Panel{
                                        CardTitle{ body: "SMS Gateway" }
                                        Body{ body: "Android-first SIM gateway. LAN and Bluetooth stay free forever." }
                                    }
                                    relay := Panel{
                                        CardTitle{ body: "SMS Relay" }
                                        Body{ body: "Optional internet path to a paired gateway. Local send does not need it." }
                                    }
                                    conn := Panel{
                                        conn_mark := Image{
                                            width: 72 height: 72
                                            fit: ImageFit.Stretch
                                            src: crate_resource("self:resources/media/wadhu-connect-logo.webp")
                                        }
                                        CardTitle{ body: "Wadhu Connect" }
                                        Body{ body: "WhatsApp Cloud API Tech Provider bridge. Businesses keep their number; apps send and receive after Embedded Signup." }
                                        open_connect := LinkBtn{ text: "Open Wadhu Connect" }
                                    }
                                }
                            }

                            about := Band{
                                Eyebrow{ body: "NAMES" }
                                about_title := Headline{ body: "Who we are" }
                                names := View{
                                    width: Fill height: Fit
                                    flow: Down
                                    spacing: 18.
                                    View{
                                        width: Fill height: Fit
                                        flow: Down
                                        spacing: 4.
                                        Eyebrow{ body: "TRADEMARK" }
                                        CardTitle{ body: "Gotigin" }
                                        Body{ body: "Memon for “find it” · pronounced go⁠-⁠tee⁠-⁠geen" }
                                        Body{ body: "Where Technology Meets Discovery" }
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Down
                                        spacing: 4.
                                        Eyebrow{ body: "COMPANY" }
                                        CardTitle{ body: "GOTIGIN SOFTWARE & HARDWARE PRIVATE LIMITED" }
                                        Body{ body: "support@gotigin.com" }
                                        Body{ body: "Director · mearaj@gmail.com" }
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Down
                                        spacing: 4.
                                        Eyebrow{ body: "BRAND" }
                                        CardTitle{ body: "Wadhu" }
                                        Body{ body: "Memon for “more” · Tools · Apps · More" }
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Down
                                        spacing: 4.
                                        Eyebrow{ body: "PRODUCTS" }
                                        // App::apply_lang puts it on the right in a
                                        // right-to-left language (Fit pieces: only
                                        // the row's own align can move them).
                                        product_names := PieceRow{
                                            CardTitlePiece{ body: "SMS Gateway ·" }
                                            CardTitlePiece{ body: "SMS Relay ·" }
                                            CardTitlePiece{ body: "Wadhu Connect" }
                                        }
                                        Body{ body: "SIM gateway, optional relay, and a WhatsApp Cloud API bridge" }
                                    }
                                }
                            }

                            // Not `close`: that id is the window caption's close
                            // button, and a lookup by it never reaches this band.
                            closing := BandAlt{
                                Eyebrow{ body: "NEXT" }
                                closing_title := Headline{ body: "Build with Wadhu." }
                                Body{ body: "A wadhu.com account is for hosted features. Local tools over LAN and Bluetooth stay free." }
                                View{
                                    width: Fill height: Fit
                                    flow: Right { wrap: true }
                                    spacing: 14.
                                    wrap_spacing: 10.
                                    cta_cancellation := GhostBtn{ text: "Cancellation" }
                                    cta_privacy_foot := GhostBtn{ text: "Privacy" }
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Down
                                    spacing: 4.
                                    Body{ body: "© 2026 GOTIGIN SOFTWARE & HARDWARE PRIVATE LIMITED" }
                                    Body{ body: "Gotigin · Wadhu · wadhu.com" }
                                }
                            }

                            // Hidden font prototypes for translated copy (never drawn; see Ui* families).
                            i18n_fonts := View{
                                visible: false
                                width: 0 height: 0
                                font_cyrillic := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiCyrillic}}}
                                font_greek := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiGreek}}}
                                font_devanagari := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiDevanagari}}}
                                font_bengali := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiBengali}}}
                                font_gurmukhi := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiGurmukhi}}}
                                font_gujarati := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiGujarati}}}
                                font_oriya := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiOriya}}}
                                font_tamil := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiTamil}}}
                                font_telugu := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiTelugu}}}
                                font_kannada := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiKannada}}}
                                font_malayalam := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiMalayalam}}}
                                font_sinhala := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiSinhala}}}
                                font_arabic := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiArabic}}}
                                font_hebrew := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiHebrew}}}
                                font_thaana := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiThaana}}}
                                font_tibetan := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiTibetan}}}
                                font_olchiki := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiOlChiki}}}
                                font_meetei := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiMeetei}}}
                                font_thai := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiThai}}}
                                font_lao := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiLao}}}
                                font_khmer := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiKhmer}}}
                                font_myanmar := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiMyanmar}}}
                                font_ethiopic := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiEthiopic}}}
                                font_armenian := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiArmenian}}}
                                font_georgian := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiGeorgian}}}
                                font_cjk_sc := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiCjkSc}}}
                                font_cjk_tc := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiCjkTc}}}
                                font_cjk_jp := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiCjkJp}}}
                                font_cjk_kr := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiCjkKr}}}
                                font_latin_ext := Label{text: "" draw_text +: {text_style: theme.font_regular{font_family: UiLatinExt}}}
                            }
                        }
                    }
                }
            }
        }
    }
}

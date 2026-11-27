//! NES video-region UI: the Emulation > Region menu, the status label, the
//! window title and the message shown when the setting changes.

use eframe::egui;

use super::menu_bar::MenuCommand;
use super::theme;
use crate::config::RegionChoice;
use crate::rom::region::RegionInfo;
use crate::texts;

/// Draws the "Region (NES)" submenu; disabled when no NES game is loaded.
pub fn region_menu(ui: &mut egui::Ui, region: Option<RegionInfo>, out: &mut Vec<MenuCommand>) {
    ui.add_enabled_ui(region.is_some(), |ui| {
        ui.menu_button("Region (NES)", |ui| {
            let Some(info) = region else {
                return;
            };
            let mut chosen = info.choice;
            for choice in RegionChoice::ALL {
                let label = if choice == RegionChoice::Auto {
                    format!(
                        "Auto  (detected: {}, {})",
                        info.detected.region,
                        info.detected.source.label()
                    )
                } else {
                    choice.label().to_string()
                };
                ui.radio_value(&mut chosen, choice, label);
            }
            ui.separator();
            ui.label(format!("Running as {}", info.describe()));
            ui.label("Changing it restarts the game.");
            if chosen != info.choice {
                out.push(MenuCommand::SetRegion(chosen));
                ui.close();
            }
        });
    });
}

/// Draws the active region at the right end of the menu bar.
pub fn status_label(ui: &mut egui::Ui, region: Option<RegionInfo>) {
    let Some(info) = region else {
        return;
    };
    let color = if info.active.is_pal() {
        theme::ACCENT
    } else {
        theme::TEXT_SECONDARY
    };
    let text = egui::RichText::new(info.active.name()).color(color);
    ui.label(text).on_hover_text(format!(
        "Video region: {}\nChange it in Emulation > Region (NES).",
        info.describe()
    ));
}

/// Window title for a loaded game; NES games show their region.
pub fn window_title(rom_name: &str, region: Option<RegionInfo>) -> String {
    match region {
        Some(info) => format!("{} - {rom_name} [{}]", texts::WINDOW_TITLE, info.active),
        None => format!("{} - {rom_name}", texts::WINDOW_TITLE),
    }
}

/// Message shown after the user changes the setting.
pub fn changed_message(info: RegionInfo) -> String {
    format!("Region set to {}; the game was restarted.", info.describe())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::region::{Detection, RegionSource, resolve};
    use ninrust_nes::Region;

    fn info(choice: RegionChoice) -> RegionInfo {
        let detected = Detection {
            region: Region::Pal,
            source: RegionSource::FileName,
        };
        resolve(choice, detected)
    }

    #[test]
    fn title_shows_the_region_for_nes_only() {
        assert_eq!(
            window_title("Golf (E)", Some(info(RegionChoice::Auto))),
            "NinRust - Golf (E) [PAL]"
        );
        assert_eq!(
            window_title("Golf", Some(info(RegionChoice::Ntsc))),
            "NinRust - Golf [NTSC]"
        );
        assert_eq!(window_title("Tetris", None), "NinRust - Tetris");
    }

    #[test]
    fn change_message_names_the_source() {
        assert_eq!(
            changed_message(info(RegionChoice::Pal)),
            "Region set to PAL (manual); the game was restarted."
        );
    }
}

use ansi_term::{Colour::Fixed, Style};
use owo_colors::OwoColorize;
use std::{collections::BTreeMap, path::PathBuf};
use zellij_tile::prelude::*;

#[derive(Default)]
struct State {
    embedded: bool,
    userspace_configuration: BTreeMap<String, String>,
    current_cwd: Option<PathBuf>,
    app_command: String,
    auto_launch: bool,
    has_launched: bool,
    all_panes: Vec<PaneInfo>,
}

impl State {
    fn handle_key_event(&mut self, key: KeyWithModifier) -> bool {
        match key.bare_key {
            BareKey::Enter => {
                self.launch_app();
                true
            }
            BareKey::Esc => {
                self.close();
                true
            }
            BareKey::Char('c') if key.has_modifiers(&[KeyModifier::Ctrl]) => {
                self.close();
                true
            }
            _ => false,
        }
    }

    /// close current plugins and its hepler pane
    fn close(&self) {
        close_plugin_pane(get_plugin_ids().plugin_id);
    }

    /// Check if there are any floating panes (excluding Ghost itself)
    fn has_floating_panes(&self) -> bool {
        let my_id = get_plugin_ids().plugin_id;
        self.all_panes
            .iter()
            .any(|p| p.is_floating && p.id != my_id)
    }

    /// Launch the configured app command or toggle if already running
    fn launch_or_toggle_app(&mut self) {
        let my_id = get_plugin_ids().plugin_id;

        // If there are floating panes (other than Ghost), hide/minimize them all
        if self.has_floating_panes() {
            // Hide all floating panes (this is like minimize)
            hide_self();
            return;
        }

        // No floating panes exist, launch Claude
        let cwd = self.current_cwd.clone();

        // get the shell args from config
        if let Some(shell) = self.userspace_configuration.get("shell") {
            if let Some(shell_flag) = self.userspace_configuration.get("shell_flag") {
                let shell_cmd = shell.to_string();
                let mut exec = PathBuf::new();
                exec.push(shell_cmd);

                let shell_args = vec![shell_flag.to_owned(), self.app_command.clone()];

                if self.embedded {
                    open_command_pane(
                        CommandToRun {
                            path: exec,
                            args: shell_args,
                            cwd,
                        },
                        BTreeMap::new(),
                    );
                } else {
                    open_command_pane_floating(
                        CommandToRun {
                            path: exec,
                            args: shell_args,
                            cwd,
                        },
                        None,
                        BTreeMap::new(),
                    );
                }

                close_plugin_pane(get_plugin_ids().plugin_id);
            }
        }
    }

    /// Renamed for clarity
    fn launch_app(&mut self) {
        self.launch_or_toggle_app();
    }
}

register_plugin!(State);

impl ZellijPlugin for State {
    fn load(&mut self, configuration: BTreeMap<String, String>) {
        self.userspace_configuration = configuration;

        // use embedded pane instead of floating if config exists
        if let Some(embedded) = self.userspace_configuration.get("embedded") {
            if embedded == "true" {
                self.embedded = true;
            }
        }

        // load app_command from config, default to "claude"
        self.app_command = self
            .userspace_configuration
            .get("app_command")
            .cloned()
            .unwrap_or_else(|| "claude".to_string());

        // load auto_launch from config, default to true
        self.auto_launch = self
            .userspace_configuration
            .get("auto_launch")
            .map(|v| v == "true")
            .unwrap_or(true);

        // Permission
        // - ReadApplicationState => for Tab and Pane update
        // - RunCommands => to run floating command terminal
        // - ChangeApplicationState => rename plugin pane, close managed paned
        request_permission(&[
            PermissionType::ReadApplicationState,
            PermissionType::RunCommands,
            PermissionType::ChangeApplicationState,
        ]);
        subscribe(&[
            EventType::ModeUpdate,
            EventType::TabUpdate,
            EventType::PaneUpdate,
            EventType::Key,
        ]);

        // get current cwd from plugin api
        self.current_cwd = Some(get_plugin_ids().initial_cwd);

        rename_plugin_pane(get_plugin_ids().plugin_id, "Ghost");
    }

    fn update(&mut self, event: Event) -> bool {
        let mut should_render = false;

        match event {
            Event::Key(key) => {
                should_render = self.handle_key_event(key);
            }
            Event::PaneUpdate(pane_manifest) => {
                // Track all panes to detect if our launched pane still exists
                // panes is a HashMap<usize, Vec<PaneInfo>>, so we need to flatten it
                self.all_panes = pane_manifest
                    .panes
                    .values()
                    .flat_map(|v| v.iter())
                    .cloned()
                    .collect();
                should_render = false;
            }
            _ => {}
        }

        should_render
    }

    fn render(&mut self, _rows: usize, _cols: usize) {
        // get the shell args from config
        if !self.userspace_configuration.contains_key("shell")
            || !self.userspace_configuration.contains_key("shell_flag")
        {
            println!(
                "{}",
                color_bold(
                    RED,
                    "Error: 'shell' (zsh|fish|bash) and 'shell_flag' (e.g '-ic') are required configuration"
                )
            );
            return;
        }

        // Auto-launch if enabled and not yet launched
        if self.auto_launch && !self.has_launched {
            self.launch_app();
            return;
        }

        println!();
        println!(
            " {} {}",
            "Ghost Launcher".cyan().bold(),
            format!("({})", self.app_command).dimmed()
        );
        println!();
        println!();
        println!(" Press {} to launch {}",
            color_bold(WHITE, "Enter"),
            self.app_command.cyan().bold()
        );
        println!();
        println!(
            " Press {} or {} to close",
            color_bold(WHITE, "Esc"),
            color_bold(WHITE, "Ctrl+c")
        );

        // Debug view
        if self
            .userspace_configuration
            .get("debug")
            .is_some_and(|x| x == "true")
        {
            println!();
            println!(
                "{} {:#?}",
                color_bold(GREEN, "Runtime configuration:"),
                self.userspace_configuration
            );
            println!("Current CWD: {:?}", self.current_cwd);
        }
    }
}

pub const CYAN: u8 = 51;
pub const GRAY_LIGHT: u8 = 238;
pub const GRAY_DARK: u8 = 245;
pub const WHITE: u8 = 15;
pub const BLACK: u8 = 16;
pub const RED: u8 = 124;
pub const GREEN: u8 = 154;
pub const ORANGE: u8 = 166;

fn color_bold(color: u8, text: &str) -> String {
    format!("{}", Style::new().fg(Fixed(color)).bold().paint(text))
}

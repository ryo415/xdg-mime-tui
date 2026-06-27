use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;

use crate::desktop::{self, DesktopEntry};
use crate::mimeapps::{self, MimeAssociation};
use crate::xdg::{self, RealRunner};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Defaults,
    Applications,
    MimeXml,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Defaults, Tab::Applications, Tab::MimeXml];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Defaults => "Defaults",
            Tab::Applications => "Applications",
            Tab::MimeXml => "MIME XML",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    None,
    MimeType,
    FilePath,
    AppSearch,
    MimeSearch,
    ManualDesktopId,
    XmlPath,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultsPane {
    MimeTypes,
    Applications,
}

#[derive(Debug)]
pub struct App {
    pub should_quit: bool,
    pub tab: Tab,
    pub focus: Focus,
    pub mime_type: String,
    pub file_path: String,
    pub app_search: String,
    pub mime_search: String,
    pub manual_desktop_id: String,
    pub xml_path: String,
    pub current_default: String,
    pub status: String,
    pub defaults_pane: DefaultsPane,
    pub mime_picker_open: bool,
    pub mime_associations: Vec<MimeAssociation>,
    pub filtered_mime_associations: Vec<usize>,
    pub desktop_entries: Vec<DesktopEntry>,
    pub filtered_entries: Vec<usize>,
    pub mime_list_state: ListState,
    pub app_list_state: ListState,
}

impl App {
    pub fn load() -> Self {
        let desktop_entries = desktop::load_desktop_entries();
        let mime_associations = mimeapps::load_mime_associations();
        let mut app = Self {
            should_quit: false,
            tab: Tab::Defaults,
            focus: Focus::None,
            mime_type: "text/plain".to_string(),
            file_path: String::new(),
            app_search: String::new(),
            mime_search: String::new(),
            manual_desktop_id: String::new(),
            xml_path: String::new(),
            current_default: String::new(),
            status: format!(
                "loaded {} MIME associations and {} desktop entries",
                mime_associations.len(),
                desktop_entries.len()
            ),
            defaults_pane: DefaultsPane::Applications,
            mime_picker_open: false,
            mime_associations,
            filtered_mime_associations: Vec::new(),
            desktop_entries,
            filtered_entries: Vec::new(),
            mime_list_state: ListState::default(),
            app_list_state: ListState::default(),
        };
        app.refresh_filter();
        app.query_default();
        app
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if self.focus != Focus::None {
            self.handle_text_input(key);
            return;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.should_quit = true;
            }
            KeyCode::Tab => self.next_tab(),
            KeyCode::BackTab => self.previous_tab(),
            KeyCode::Down | KeyCode::Char('j') => self.next_list_item(),
            KeyCode::Up | KeyCode::Char('k') => self.previous_list_item(),
            KeyCode::Char('/') => self.focus = Focus::AppSearch,
            KeyCode::Char('s') if self.tab == Tab::Defaults => self.open_mime_picker(),
            KeyCode::Char('r') => self.reload_desktop_entries(),
            KeyCode::Char('+') if self.tab == Tab::Defaults => self.add_selected_association(),
            KeyCode::Enter => {
                if self.tab == Tab::Defaults {
                    if self.mime_picker_open {
                        self.select_mime_association();
                    } else {
                        self.set_selected_default();
                    }
                }
            }
            KeyCode::Char('m') if self.tab == Tab::Defaults => self.focus = Focus::MimeType,
            KeyCode::Char('f') if self.tab == Tab::Defaults => self.focus = Focus::FilePath,
            KeyCode::Char('a') if self.tab == Tab::Defaults => self.focus = Focus::ManualDesktopId,
            KeyCode::Char('d') if self.tab == Tab::Defaults => self.query_default(),
            KeyCode::Char('y') if self.tab == Tab::Defaults => self.query_filetype(),
            KeyCode::Char('p') if self.tab == Tab::MimeXml => self.focus = Focus::XmlPath,
            KeyCode::Char('i') if self.tab == Tab::MimeXml => self.install_xml(),
            KeyCode::Char('u') if self.tab == Tab::MimeXml => self.uninstall_xml(),
            _ => {}
        }
    }

    pub fn selected_entry(&self) -> Option<&DesktopEntry> {
        let selected = self.app_list_state.selected()?;
        let entry_index = *self.filtered_entries.get(selected)?;
        self.desktop_entries.get(entry_index)
    }

    pub fn selected_desktop_id(&self) -> Option<String> {
        if !self.manual_desktop_id.trim().is_empty() {
            return Some(self.manual_desktop_id.trim().to_string());
        }
        self.selected_entry().map(|entry| entry.id.clone())
    }

    fn handle_text_input(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Down if self.focus == Focus::MimeSearch => self.next_mime_association(),
            KeyCode::Up if self.focus == Focus::MimeSearch => self.previous_mime_association(),
            KeyCode::Esc => {
                if self.focus == Focus::MimeSearch {
                    self.mime_picker_open = false;
                }
                self.focus = Focus::None;
            }
            KeyCode::Enter => {
                let focus = self.focus;
                self.focus = Focus::None;
                match focus {
                    Focus::MimeType => {
                        self.refresh_filter();
                        self.query_default();
                    }
                    Focus::FilePath => self.query_filetype(),
                    Focus::AppSearch => self.refresh_filter(),
                    Focus::MimeSearch => self.select_mime_association(),
                    Focus::ManualDesktopId => self.set_selected_default(),
                    Focus::XmlPath => {}
                    Focus::None => {}
                }
            }
            KeyCode::Backspace => {
                self.input_mut().pop();
                if matches!(
                    self.focus,
                    Focus::AppSearch | Focus::MimeSearch | Focus::MimeType
                ) {
                    self.refresh_filter();
                }
            }
            KeyCode::Char(ch)
                if key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT =>
            {
                self.input_mut().push(ch);
                if matches!(
                    self.focus,
                    Focus::AppSearch | Focus::MimeSearch | Focus::MimeType
                ) {
                    self.refresh_filter();
                }
            }
            _ => {}
        }
    }

    fn input_mut(&mut self) -> &mut String {
        match self.focus {
            Focus::MimeType => &mut self.mime_type,
            Focus::FilePath => &mut self.file_path,
            Focus::AppSearch => &mut self.app_search,
            Focus::MimeSearch => &mut self.mime_search,
            Focus::ManualDesktopId => &mut self.manual_desktop_id,
            Focus::XmlPath => &mut self.xml_path,
            Focus::None => &mut self.status,
        }
    }

    fn next_tab(&mut self) {
        let index = Tab::ALL
            .iter()
            .position(|tab| *tab == self.tab)
            .unwrap_or(0);
        self.tab = Tab::ALL[(index + 1) % Tab::ALL.len()];
        self.focus = Focus::None;
        self.mime_picker_open = false;
        if self.tab != Tab::Defaults {
            self.defaults_pane = DefaultsPane::Applications;
        }
        self.refresh_filter();
    }

    fn previous_tab(&mut self) {
        let index = Tab::ALL
            .iter()
            .position(|tab| *tab == self.tab)
            .unwrap_or(0);
        self.tab = Tab::ALL[(index + Tab::ALL.len() - 1) % Tab::ALL.len()];
        self.focus = Focus::None;
        self.mime_picker_open = false;
        if self.tab == Tab::Defaults {
            self.defaults_pane = DefaultsPane::Applications;
        }
        self.refresh_filter();
    }

    fn next_list_item(&mut self) {
        if self.tab == Tab::Defaults && self.mime_picker_open {
            self.next_mime_association();
        } else {
            self.next_entry();
        }
    }

    fn previous_list_item(&mut self) {
        if self.tab == Tab::Defaults && self.mime_picker_open {
            self.previous_mime_association();
        } else {
            self.previous_entry();
        }
    }

    fn next_entry(&mut self) {
        if self.filtered_entries.is_empty() {
            self.app_list_state.select(None);
            return;
        }
        let selected = self.app_list_state.selected().unwrap_or(0);
        self.app_list_state
            .select(Some((selected + 1) % self.filtered_entries.len()));
    }

    fn previous_entry(&mut self) {
        if self.filtered_entries.is_empty() {
            self.app_list_state.select(None);
            return;
        }
        let selected = self.app_list_state.selected().unwrap_or(0);
        self.app_list_state.select(Some(
            (selected + self.filtered_entries.len() - 1) % self.filtered_entries.len(),
        ));
    }

    fn refresh_filter(&mut self) {
        self.filtered_mime_associations =
            mimeapps::filter_mime_associations(&self.mime_associations, &self.mime_search);
        if self.filtered_mime_associations.is_empty() {
            self.mime_list_state.select(None);
        } else if self
            .mime_list_state
            .selected()
            .is_none_or(|selected| selected >= self.filtered_mime_associations.len())
        {
            self.mime_list_state.select(Some(0));
        }

        let mime_filter = if self.tab == Tab::Defaults {
            self.mime_type.as_str()
        } else {
            ""
        };
        let extra_desktop_ids = if self.tab == Tab::Defaults {
            self.associated_desktop_ids()
        } else {
            Vec::new()
        };
        self.filtered_entries = desktop::filter_entries_with_extra_ids(
            &self.desktop_entries,
            &self.app_search,
            mime_filter,
            &extra_desktop_ids,
        );
        if self.filtered_entries.is_empty() {
            self.app_list_state.select(None);
        } else if self
            .app_list_state
            .selected()
            .is_none_or(|selected| selected >= self.filtered_entries.len())
        {
            self.app_list_state.select(Some(0));
        }
    }

    fn reload_desktop_entries(&mut self) {
        self.desktop_entries = desktop::load_desktop_entries();
        self.mime_associations = mimeapps::load_mime_associations();
        self.refresh_filter();
        self.status = format!(
            "reloaded {} MIME associations and {} desktop entries",
            self.mime_associations.len(),
            self.desktop_entries.len()
        );
    }

    fn next_mime_association(&mut self) {
        if self.filtered_mime_associations.is_empty() {
            self.mime_list_state.select(None);
            return;
        }
        let selected = self.mime_list_state.selected().unwrap_or(0);
        self.mime_list_state
            .select(Some((selected + 1) % self.filtered_mime_associations.len()));
    }

    fn previous_mime_association(&mut self) {
        if self.filtered_mime_associations.is_empty() {
            self.mime_list_state.select(None);
            return;
        }
        let selected = self.mime_list_state.selected().unwrap_or(0);
        self.mime_list_state.select(Some(
            (selected + self.filtered_mime_associations.len() - 1)
                % self.filtered_mime_associations.len(),
        ));
    }

    pub fn selected_mime_association(&self) -> Option<&MimeAssociation> {
        let selected = self.mime_list_state.selected()?;
        let association_index = *self.filtered_mime_associations.get(selected)?;
        self.mime_associations.get(association_index)
    }

    fn select_mime_association(&mut self) {
        let Some(mime_type) = self
            .selected_mime_association()
            .map(|association| association.mime_type.clone())
        else {
            self.status = "select a MIME type".to_string();
            return;
        };
        self.mime_type = mime_type;
        self.mime_picker_open = false;
        self.defaults_pane = DefaultsPane::Applications;
        self.refresh_filter();
        self.query_default();
    }

    fn open_mime_picker(&mut self) {
        self.mime_picker_open = true;
        self.defaults_pane = DefaultsPane::MimeTypes;
        self.focus = Focus::MimeSearch;
        self.refresh_filter();
    }

    fn query_default(&mut self) {
        if self.mime_type.trim().is_empty() {
            self.status = "MIME type is empty".to_string();
            return;
        }
        match xdg::query_default(&RealRunner, self.mime_type.trim()) {
            Ok(default) => {
                self.current_default = default;
                self.status = "queried current default".to_string();
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    fn query_filetype(&mut self) {
        if self.file_path.trim().is_empty() {
            self.status = "file path is empty".to_string();
            return;
        }
        let path = PathBuf::from(self.file_path.trim());
        match xdg::query_filetype(&RealRunner, &path) {
            Ok(mime_type) => {
                self.mime_type = mime_type;
                self.refresh_filter();
                self.query_default();
                self.status = format!("detected MIME type: {}", self.mime_type);
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    fn set_selected_default(&mut self) {
        let Some(desktop_id) = self.selected_desktop_id() else {
            self.status = "select an application or enter a desktop id".to_string();
            return;
        };
        if let Some(entry) = self.selected_entry()
            && self.manual_desktop_id.trim().is_empty()
            && !entry.supports(self.mime_type.trim())
            && !self.is_associated_desktop_id(&entry.id)
        {
            self.status = format!(
                "{} is not associated with {}. Press + to add it first",
                entry.id,
                self.mime_type.trim()
            );
            return;
        }
        match xdg::set_default(&RealRunner, &desktop_id, self.mime_type.trim()) {
            Ok(default) => {
                self.current_default = default;
                self.status = format!("default for {} is now {}", self.mime_type, desktop_id);
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    fn add_selected_association(&mut self) {
        let Some(desktop_id) = self.selected_desktop_id() else {
            self.status = "select an application or enter a desktop id".to_string();
            return;
        };
        if self.mime_type.trim().is_empty() {
            self.status = "MIME type is empty".to_string();
            return;
        }

        match mimeapps::add_user_added_association(self.mime_type.trim(), &desktop_id) {
            Ok(path) => {
                self.mime_associations = mimeapps::load_mime_associations();
                self.refresh_filter();
                self.defaults_pane = DefaultsPane::Applications;
                self.status = format!(
                    "added {} as an association for {} in {}",
                    desktop_id,
                    self.mime_type,
                    path.display()
                );
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    fn associated_desktop_ids(&self) -> Vec<String> {
        self.mime_associations
            .iter()
            .find(|association| association.mime_type == self.mime_type.trim())
            .map(|association| {
                association
                    .default_apps
                    .iter()
                    .chain(association.added_apps.iter())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn is_associated_desktop_id(&self, desktop_id: &str) -> bool {
        self.associated_desktop_ids()
            .iter()
            .any(|associated| associated == desktop_id)
    }

    fn install_xml(&mut self) {
        self.mime_xml_action(true);
    }

    fn uninstall_xml(&mut self) {
        self.mime_xml_action(false);
    }

    fn mime_xml_action(&mut self, install: bool) {
        if self.xml_path.trim().is_empty() {
            self.status = "XML path is empty".to_string();
            return;
        }
        let path = PathBuf::from(self.xml_path.trim());
        let result = if install {
            xdg::install_mime_xml(&RealRunner, &path)
        } else {
            xdg::uninstall_mime_xml(&RealRunner, &path)
        };
        match result {
            Ok(output) => {
                let action = if install { "installed" } else { "uninstalled" };
                self.status = if output.is_empty() {
                    format!("{action} {}", path.display())
                } else {
                    output
                };
            }
            Err(error) => self.status = error.to_string(),
        }
    }
}

//! What the profile editor holds: the profile's text, which is what is
//! previewed and saved, and the form over it. An edit in the form writes
//! the text anew; text typed in the text view is kept as typed, and the
//! form is read from it again when the form is shown.

use logsy_parser::{FieldForm, ProfileForm, ProfileLimits};

/// Which view of the profile is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditorView {
    /// The form.
    Form,
    /// The TOML text.
    Text,
}

/// The profile being edited.
#[derive(Clone, Debug)]
pub(crate) struct ProfileEditor {
    /// What it is made from, in words: "a copy of Log4j".
    origin: String,
    text: String,
    /// The text as it was last saved, or as it was opened; changes are
    /// what differs from it.
    kept: String,
    /// The form of the text, while the form is shown.
    form: Option<ProfileForm>,
    /// Why the form cannot show the text, after the text view asked for it.
    form_problem: Option<String>,
    /// The path typed for "Save as…".
    pub(crate) path: String,
}

impl ProfileEditor {
    /// An editor of `text`, shown in the form if the form can hold it.
    /// `origin` says what it is made from.
    pub(crate) fn new(text: String, origin: &str) -> Self {
        let mut editor = Self {
            origin: origin.to_owned(),
            kept: text.clone(),
            text,
            form: None,
            form_problem: None,
            path: String::new(),
        };
        editor.show_form();
        editor.form_problem = None;
        editor
    }

    /// What it is made from, in words.
    pub(crate) fn origin(&self) -> &str {
        &self.origin
    }

    /// The text, as previewed and saved.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// The view shown.
    pub(crate) fn view(&self) -> EditorView {
        match self.form {
            Some(_) => EditorView::Form,
            None => EditorView::Text,
        }
    }

    /// Why the text view could not show the form, if it was asked to.
    pub(crate) fn form_problem(&self) -> Option<&str> {
        self.form_problem.as_deref()
    }

    /// Changes the form with `edit`, and writes the text anew if it changed.
    /// Nothing happens in the text view.
    pub(crate) fn edit_form(&mut self, edit: impl FnOnce(&mut ProfileForm)) {
        let Some(form) = &mut self.form else {
            return;
        };
        let before = form.clone();
        edit(form);
        if *form != before {
            self.text = form.to_text();
        }
    }

    /// Adds a field whose pattern is still to be written.
    pub(crate) fn add_field(&mut self) {
        self.edit_form(|form| {
            let name = format!("field_{}", form.fields.len() + 1);
            form.fields.push(FieldForm::new(&name));
        });
    }

    /// Removes field `index`, if there is one.
    pub(crate) fn remove_field(&mut self, index: usize) {
        self.edit_form(|form| {
            if index < form.fields.len() {
                form.fields.remove(index);
            }
        });
    }

    /// The text to edit in the text view; the form is read again from it
    /// when it is shown.
    pub(crate) fn text_mut(&mut self) -> Option<&mut String> {
        match self.form {
            Some(_) => None,
            None => Some(&mut self.text),
        }
    }

    /// Shows the text, as it is.
    pub(crate) fn show_text(&mut self) {
        self.form = None;
        self.form_problem = None;
    }

    /// Shows the form, read from the text, which is kept. A text the form
    /// cannot hold stays in the text view, and why is said.
    pub(crate) fn show_form(&mut self) {
        match ProfileForm::read(&self.text, &ProfileLimits::default()) {
            Ok(form) => {
                self.form = Some(form);
                self.form_problem = None;
            }
            Err(error) => {
                self.form = None;
                self.form_problem = Some(format!(
                    "The form cannot show this text: {error}. Correct it here first."
                ));
            }
        }
    }

    /// Whether the text differs from what was last saved or opened.
    pub(crate) fn is_changed(&self) -> bool {
        self.text != self.kept
    }

    /// Keeps that `text` was saved; it is unchanged from now if it is the
    /// text now.
    pub(crate) fn saved(&mut self, text: &str) {
        text.clone_into(&mut self.kept);
    }
}

#[cfg(test)]
mod tests {
    use logsy_parser::{BuiltinProfile, ParserProfile, copy_profile_text};

    use super::*;

    fn copy_of(builtin: BuiltinProfile) -> ProfileEditor {
        let text = copy_profile_text(builtin.text(), &ProfileLimits::default());
        ProfileEditor::new(text.unwrap_or_default(), "a copy")
    }

    #[test]
    fn a_copy_opens_in_the_form_unchanged_and_a_form_edit_writes_the_text() {
        let mut editor = copy_of(BuiltinProfile::GenericTextUtc);
        assert_eq!(editor.view(), EditorView::Form);
        assert!(!editor.is_changed());
        let before = editor.text().to_owned();
        // An edit that changes nothing keeps the text as it was, comments
        // included.
        editor.edit_form(|form| form.name = form.name.clone());
        assert_eq!(editor.text(), before);
        editor.edit_form(|form| "Store application log".clone_into(&mut form.name));
        assert!(editor.is_changed());
        let parsed = ParserProfile::parse(editor.text(), &ProfileLimits::default());
        let name = parsed.map(|profile| profile.name().to_owned());
        assert_eq!(name.ok().as_deref(), Some("Store application log"));
    }

    #[test]
    fn typed_text_is_kept_as_typed_and_the_form_is_read_from_it() {
        let mut editor = copy_of(BuiltinProfile::Log4j);
        editor.show_text();
        assert_eq!(editor.view(), EditorView::Text);
        assert!(editor.text_mut().is_some());
        let typed = format!("{}# mine\n", editor.text());
        if let Some(text) = editor.text_mut() {
            typed.clone_into(text);
        }
        editor.show_form();
        assert_eq!(editor.view(), EditorView::Form);
        assert_eq!(editor.text(), typed, "switching keeps the text");
        editor.show_text();
        assert_eq!(editor.text(), typed);
    }

    #[test]
    fn a_text_the_form_cannot_hold_stays_in_the_text_view_with_the_reason() {
        let mut editor = copy_of(BuiltinProfile::Log4j);
        editor.show_text();
        if let Some(text) = editor.text_mut() {
            text.push_str("colour = \"red\"\n");
        }
        editor.show_form();
        assert_eq!(editor.view(), EditorView::Text);
        let why = editor.form_problem().unwrap_or_default();
        assert!(why.contains("`multiline.colour`"), "{why}");
        editor.edit_form(|form| form.name.clear());
        assert!(editor.text().contains("colour"), "the form edits nothing");
    }

    #[test]
    fn fields_are_added_and_removed_and_saving_ends_the_changes() {
        let mut editor = copy_of(BuiltinProfile::GenericText);
        editor.add_field();
        editor.add_field();
        let form = |editor: &ProfileEditor| {
            ProfileForm::read(editor.text(), &ProfileLimits::default()).unwrap_or_default()
        };
        let names: Vec<_> = form(&editor)
            .fields
            .into_iter()
            .map(|field| field.name)
            .collect();
        assert_eq!(names, ["field_1", "field_2"]);
        editor.remove_field(0);
        editor.remove_field(9);
        assert_eq!(form(&editor).fields.len(), 1);
        assert!(editor.is_changed());
        let text = editor.text().to_owned();
        editor.saved(&text);
        assert!(!editor.is_changed());
    }
}

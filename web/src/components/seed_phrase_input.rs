use leptos::{html::Input, prelude::*};
use wasm_bindgen::JsCast;
use web_sys::Event;

use crate::translations::TranslationKey;

const WORD_COUNTS: &[usize] = &[12, 15, 18, 21, 24];
const MAX_WORD_COUNT: usize = 24;

#[derive(Clone, PartialEq)]
pub enum WordValidationState {
    Empty,
    Valid,
    Invalid,
    Focused,
}

#[component]
pub fn SeedPhraseInput(#[prop(into)] on_change: Callback<String>) -> impl IntoView {
    let (word_count, set_word_count) = signal(WORD_COUNTS[0]);
    let (word_values, set_word_values) = signal(vec!["".to_string(); MAX_WORD_COUNT]);
    let (focused_index, set_focused_index) = signal::<Option<usize>>(None);
    let (warning_message, set_warning_message) = signal::<Option<String>>(None);
    let input_refs = (0..MAX_WORD_COUNT)
        .map(|_| NodeRef::<Input>::new())
        .collect::<Vec<_>>();

    let validate_word = move |word: &str| -> bool {
        if word.is_empty() {
            return false;
        }
        intear_seed_phrase::english_wordlist()
            .iter()
            .any(|&w| w == word.to_lowercase().as_str())
    };

    let find_auto_completion = move |prefix: &str| -> Option<String> {
        if prefix.is_empty() {
            return None;
        }

        let prefix_lower = prefix.to_lowercase();
        let matches: Vec<&str> = intear_seed_phrase::english_wordlist()
            .iter()
            .filter(|&word| word.starts_with(&prefix_lower))
            .copied()
            .collect();

        if let Ok([single_completion]) = <[&str; 1]>::try_from(matches) {
            if single_completion.len() > prefix.len() {
                Some(single_completion.to_string())
            } else {
                None
            }
        } else {
            None
        }
    };

    let focus_input_at_position = |input_ref: &NodeRef<Input>, position: u32| {
        if let Some(element) = input_ref.get_untracked() {
            let _ = element.focus();
            let _ = element.set_selection_range(position, position);
        }
    };

    let move_to_next_field = {
        let input_refs = input_refs.clone();
        move |current_index: usize, cursor_position: u32| {
            if current_index < word_count.get_untracked() - 1
                && let Some(next_input) = input_refs.get(current_index + 1)
            {
                focus_input_at_position(next_input, cursor_position);
            }
        }
    };

    let move_to_previous_field = {
        let input_refs = input_refs.clone();
        move |current_index: usize, cursor_position: u32| {
            if current_index > 0
                && let Some(prev_input) = input_refs.get(current_index - 1)
            {
                focus_input_at_position(prev_input, cursor_position);
            }
        }
    };

    let get_word_state = move |index: usize| -> WordValidationState {
        let words = word_values.get();
        if Some(index) == focused_index.get() {
            WordValidationState::Focused
        } else if words[index].is_empty() {
            WordValidationState::Empty
        } else if validate_word(&words[index]) {
            WordValidationState::Valid
        } else {
            WordValidationState::Invalid
        }
    };

    let get_border_style = move |state: WordValidationState| -> &'static str {
        match state {
            WordValidationState::Valid => "border: 2px solid rgb(34 197 94);",
            WordValidationState::Invalid => "border: 2px solid rgb(239 68 68);",
            WordValidationState::Focused => "border: 2px solid rgb(255 255 255);",
            WordValidationState::Empty => "border: 2px solid rgb(75 85 99);",
        }
    };

    let update_seed_phrase = move || {
        let phrase = word_values.get()[..word_count.get()].join(" ");
        on_change.run(phrase.trim().to_string());
    };

    let handle_word_change = {
        let input_refs = input_refs.clone();
        move |index: usize, value: String| {
            let trimmed_value = value.trim().to_lowercase();
            set_word_values.update(|words| {
                words[index] = trimmed_value.clone();
            });
            update_seed_phrase();

            // If a valid word is entered, move to next field
            if !trimmed_value.is_empty()
                && validate_word(&trimmed_value)
                && index < word_count.get_untracked() - 1
                && let Some(next_input) = input_refs.get(index + 1)
                && let Some(element) = next_input.get()
            {
                let _ = element.focus();
            }
        }
    };

    let handle_paste = move |event: Event, target_index: usize| {
        if let Ok(clipboard_event) = event.dyn_into::<web_sys::ClipboardEvent>()
            && let Some(clipboard_data) = clipboard_event.clipboard_data()
            && let Ok(pasted_text) = clipboard_data.get_data("text")
        {
            let words: Vec<&str> = pasted_text.split_whitespace().collect();

            if words.len() == 13 {
                set_warning_message.set(Some(
                    TranslationKey::ComponentsSeedPhraseInputWarningHotWallet13Words.format(&[]),
                ));
            } else if WORD_COUNTS.contains(&words.len()) {
                set_warning_message.set(None);
                let mut new_words: Vec<String> =
                    words.iter().map(|&w| w.trim().to_lowercase()).collect();
                new_words.resize(MAX_WORD_COUNT, "".to_string());

                set_word_count.set(words.len());
                set_word_values.set(new_words);
                update_seed_phrase();
            } else if words.len() > 1 && words.len() < word_count.get_untracked() {
                // If we have multiple words but less than required, fill from target index
                set_warning_message.set(None);
                set_word_values.update(|current_words| {
                    for (i, &word) in words.iter().enumerate() {
                        if target_index + i < word_count.get_untracked() {
                            current_words[target_index + i] = word.trim().to_lowercase();
                        }
                    }
                });
                update_seed_phrase();
            }
            clipboard_event.prevent_default();
        }
    };

    let handle_key_down = {
        let input_refs = input_refs.clone();
        move |event: web_sys::KeyboardEvent, index: usize| {
            set_warning_message.set(None);
            let key = event.key();
            match key.as_str() {
                " " | "Enter" => {
                    // Completion + move to next field
                    if let Some(completion) =
                        find_auto_completion(&word_values.get_untracked()[index])
                    {
                        set_word_values.update(|words| {
                            words[index] = completion.clone();
                        });
                        update_seed_phrase();
                    }

                    move_to_next_field(index, 0);
                    event.prevent_default();
                }
                "Backspace" => {
                    // If current field is empty, move to previous field
                    let current_word = word_values.get_untracked()[index].clone();
                    if current_word.is_empty() && index > 0 {
                        move_to_previous_field(index, u32::MAX);
                        event.prevent_default();
                    }
                }
                "ArrowRight" => {
                    if event.ctrl_key() {
                        // Completion + move to end of next word if at end of current word
                        if let Some(target) = event.target()
                            && let Ok(input_element) =
                                target.dyn_into::<web_sys::HtmlInputElement>()
                        {
                            let cursor_pos = input_element
                                .selection_start()
                                .unwrap_or(Some(0))
                                .unwrap_or(0) as usize;
                            let word_length = word_values.get_untracked()[index].len();

                            if cursor_pos >= word_length {
                                if let Some(completion) =
                                    find_auto_completion(&word_values.get_untracked()[index])
                                {
                                    set_word_values.update(|words| {
                                        words[index] = completion.clone();
                                    });
                                    update_seed_phrase();
                                }

                                if index < word_count.get_untracked() - 1
                                    && let Some(next_input) = input_refs.get(index + 1)
                                    && let Some(element) = next_input.get_untracked()
                                {
                                    let _ = element.focus();
                                    let next_word_length =
                                        word_values.get_untracked()[index + 1].len() as u32;
                                    let _ = element
                                        .set_selection_range(next_word_length, next_word_length);
                                    event.prevent_default();
                                }
                            }
                        }
                    } else {
                        // Completion + navigate to next word if cursor is at the end of current word
                        if let Some(target) = event.target()
                            && let Ok(input_element) =
                                target.dyn_into::<web_sys::HtmlInputElement>()
                        {
                            let cursor_pos = input_element
                                .selection_start()
                                .unwrap_or(Some(0))
                                .unwrap_or(0) as usize;
                            let word_length = word_values.get_untracked()[index].len();

                            if cursor_pos >= word_length {
                                if let Some(completion) =
                                    find_auto_completion(&word_values.get_untracked()[index])
                                {
                                    set_word_values.update(|words| {
                                        words[index] = completion.clone();
                                    });
                                    update_seed_phrase();
                                }

                                if index < word_count.get_untracked() - 1
                                    && let Some(next_input) = input_refs.get(index + 1)
                                    && let Some(element) = next_input.get_untracked()
                                {
                                    let _ = element.focus();
                                    let _ = element.set_selection_range(0, 0);
                                    event.prevent_default();
                                }
                            }
                        }
                    }
                }
                "ArrowLeft" => {
                    if event.ctrl_key() {
                        // Move to start of previous word if at start of current word
                        if let Some(target) = event.target()
                            && let Ok(input_element) =
                                target.dyn_into::<web_sys::HtmlInputElement>()
                        {
                            let cursor_pos = input_element
                                .selection_start()
                                .unwrap_or(Some(0))
                                .unwrap_or(0) as usize;

                            if cursor_pos == 0
                                && index > 0
                                && let Some(prev_input) = input_refs.get(index - 1)
                                && let Some(element) = prev_input.get_untracked()
                            {
                                let _ = element.focus();
                                let _ = element.set_selection_range(0, 0);
                                event.prevent_default();
                            }
                        }
                    } else {
                        // avigate to previous word if cursor is at the start of current word
                        if let Some(target) = event.target()
                            && let Ok(input_element) =
                                target.dyn_into::<web_sys::HtmlInputElement>()
                        {
                            let cursor_pos = input_element
                                .selection_start()
                                .unwrap_or(Some(0))
                                .unwrap_or(0) as usize;

                            if cursor_pos == 0
                                && index > 0
                                && let Some(prev_input) = input_refs.get(index - 1)
                                && let Some(element) = prev_input.get_untracked()
                            {
                                let _ = element.focus();
                                // Set cursor to end of previous field
                                let _ = element.set_selection_range(u32::MAX, u32::MAX);
                                event.prevent_default();
                            }
                        }
                    }
                }
                "ArrowDown" => {
                    // Navigate to word in next row (4 words per row in grid)
                    let next_row_index = index + 3;
                    if next_row_index < word_count.get_untracked()
                        && let Some(target) = event.target()
                        && let Ok(input_element) = target.dyn_into::<web_sys::HtmlInputElement>()
                    {
                        let cursor_pos = input_element
                            .selection_start()
                            .unwrap_or(Some(0))
                            .unwrap_or(0) as usize;

                        if let Some(next_input) = input_refs.get(next_row_index)
                            && let Some(element) = next_input.get_untracked()
                        {
                            let _ = element.focus();
                            // Set cursor position to min(target word length, current cursor position)
                            let target_word_length =
                                word_values.get_untracked()[next_row_index].len();
                            let new_cursor_pos = cursor_pos.min(target_word_length) as u32;
                            let _ = element.set_selection_range(new_cursor_pos, new_cursor_pos);
                            event.prevent_default();
                        }
                    }
                }
                "ArrowUp"
                    // Navigate to word in previous row (4 words per row in grid)
                    if index >= 3 => {
                        let prev_row_index = index - 3;
                        if let Some(target) = event.target()
                            && let Ok(input_element) =
                                target.dyn_into::<web_sys::HtmlInputElement>()
                        {
                            let cursor_pos = input_element
                                .selection_start()
                                .unwrap_or(Some(0))
                                .unwrap_or(0) as usize;

                            if let Some(prev_input) = input_refs.get(prev_row_index)
                                && let Some(element) = prev_input.get_untracked()
                            {
                                let _ = element.focus();
                                // Set cursor position to min(target word length, current cursor position)
                                let target_word_length =
                                    word_values.get_untracked()[prev_row_index].len();
                                let new_cursor_pos = cursor_pos.min(target_word_length) as u32;
                                let _ = element.set_selection_range(new_cursor_pos, new_cursor_pos);
                                event.prevent_default();
                            }
                        }
                    }
                "Tab" => {
                    // Completion
                    if let Some(completion) =
                        find_auto_completion(&word_values.get_untracked()[index])
                    {
                        set_word_values.update(|words| {
                            words[index] = completion.clone();
                        });
                        update_seed_phrase();

                        // Don't prevent default - browser will move to next field
                    }
                }
                _ => {}
            }
        }
    };

    view! {
        <div class="space-y-4">
            <label class="block text-neutral-400 text-sm font-medium">
                {move || TranslationKey::ComponentsSeedPhraseInputLabel.format(&[])}
            </label>

            {move || {
                if let Some(warning) = warning_message.get() {
                    view! {
                        <div class="bg-yellow-900/20 border border-yellow-600/50 rounded-lg px-4 py-3 text-yellow-400 text-sm">
                            {warning}
                        </div>
                    }
                        .into_any()
                } else {
                    ().into_any()
                }
            }}

            <div class="flex items-center gap-2">
                <span class="text-neutral-400 text-sm">
                    {move || TranslationKey::ComponentsSeedPhraseInputWordCountLabel.format(&[])}
                </span>
                {WORD_COUNTS
                    .into_iter()
                    .map(|&count| {
                        view! {
                            <button
                                type="button"
                                class="flex-1 py-1 rounded-lg border text-white text-sm transition-all duration-200 cursor-pointer"
                                style=move || {
                                    if word_count.get() == count {
                                        "border-color: rgb(96 165 250); background-color: rgb(59 130 246 / 0.1);"
                                    } else {
                                        "border-color: rgb(55 65 81); background-color: transparent;"
                                    }
                                }
                                on:click=move |_| {
                                    set_warning_message.set(None);
                                    set_word_count.set(count);
                                    update_seed_phrase();
                                }
                            >
                                {count}
                            </button>
                        }
                    })
                    .collect::<Vec<_>>()}
            </div>

            <div class="grid grid-cols-3 gap-3">
                <For
                    each=move || 0..word_count.get()
                    key=|index| *index
                    children=move |index| {
                        let input_ref = input_refs[index];
                        let handle_key_down_clone = handle_key_down.clone();
                        let handle_word_change_clone = handle_word_change.clone();
                        view! {
                            <div class="relative">
                                <div class="absolute -top-1 -left-1 text-xs text-neutral-500 bg-neutral-950 px-1 z-10 rounded-full">
                                    {format!("{}", index + 1)}
                                </div>
                                <div class="relative">
                                    <input
                                        node_ref=input_ref
                                        type="text"
                                        class="w-full bg-neutral-900/50 text-white rounded-lg px-3 py-2 focus:outline-none transition-all duration-200 text-base font-mono relative"
                                        style=move || get_border_style(get_word_state(index))
                                        prop:value=move || word_values.get()[index].clone()
                                        on:input=move |ev| {
                                            let value = event_target_value(&ev);
                                            handle_word_change_clone(index, value);
                                        }
                                        on:focus=move |_| set_focused_index.set(Some(index))
                                        on:blur=move |_| set_focused_index.set(None)
                                        on:paste=move |ev| handle_paste(ev.into(), index)
                                        on:keydown=move |ev| handle_key_down_clone(ev, index)
                                        autocomplete="off"
                                        spellcheck="false"
                                    />
                                    // Auto-completion overlay
                                    {move || {
                                        if let Some(completion) = find_auto_completion(
                                            &word_values.get()[index],
                                        ) {
                                            let current_word = word_values.get()[index].clone();
                                            let suffix = &completion[current_word.len()..];
                                            view! {
                                                <div class="absolute inset-0 pointer-events-none z-10 flex items-center">
                                                    <div class="px-3 py-2 text-base font-mono text-neutral-400">
                                                        <span class="invisible">{current_word}</span>
                                                        <span>{suffix}</span>
                                                    </div>
                                                </div>
                                            }
                                                .into_any()
                                        } else {
                                            ().into_any()
                                        }
                                    }}
                                </div>
                            </div>
                        }
                    }
                />
            </div>
        </div>
    }
}

#![allow(clippy::float_arithmetic)] // Not important for UI layout

use leptos::{html::Div, prelude::*};
use leptos_icons::*;
use leptos_router::{components::*, hooks::use_location};
use leptos_use::use_window_size;
use rand::{Rng, rngs::OsRng};
use std::time::Duration;
use web_sys::TouchEvent;

use crate::{
    components::header::WalletHeader,
    contexts::network_context::{Network, NetworkContext},
    translations::TranslationKey,
};
use crate::{
    components::password_unlock::PasswordUnlockOverlay,
    contexts::{
        account_selector_context::AccountSelectorContext, config_context::BackgroundGroup,
        modal_context::ModalContext, search_context::provide_search_context,
    },
};
use crate::{
    components::transaction_queue_overlay::TransactionQueueOverlay,
    contexts::accounts_context::AccountsContext, contexts::config_context::ConfigContext,
};

/// Height of the bottom navbar with buttons
const BOTTOM_NAV_HEIGHT_PX: u32 = 64;
/// Only perform accounts swipe if swipe X is at least this amount
const SWIPE_X_THRESHOLD_PX: f64 = 60.0;
/// Distance from left edge to trigger account selector - scales with viewport width up to a maximum
fn left_edge_threshold() -> f64 {
    let viewport_width = window().inner_width().unwrap().as_f64().unwrap();
    (viewport_width * 0.15).min(100.0)
}

fn get_random_background(background_group: BackgroundGroup, width: f64) -> String {
    if width < 960.0 {
        return "".to_string();
    }
    let mut rng = OsRng;
    let random_num = rng.r#gen_range(1..=background_group.get_count());
    format!("/{}-{}.webp", background_group.get_prefix(), random_num)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum MovementDirection {
    Horizontal,
    Vertical,
}

#[derive(Clone)]
struct NavItem {
    path: &'static str,
    icon: icondata::Icon,
}

#[component]
pub fn Layout(children: ChildrenFn) -> impl IntoView {
    provide_search_context();

    let location = use_location();
    let (slide_direction, set_slide_direction) = signal("");
    let (prev_path, set_prev_path) = signal("".to_string());
    let (touch_start_x, set_touch_start_x) = signal(0.0);
    let (touch_start_y, set_touch_start_y) = signal(0.0);
    let (initial_movement_direction, set_initial_movement_direction) =
        signal(Option::<MovementDirection>::None);
    let (is_left_edge_swipe, set_is_left_edge_swipe) = signal(false);
    let AccountSelectorContext {
        set_swipe_progress: set_account_selector_progress,
        set_expanded: set_account_selector_state,
        ..
    } = expect_context::<AccountSelectorContext>();
    let NetworkContext { network } = expect_context::<NetworkContext>();
    let AccountsContext { accounts, .. } = expect_context::<AccountsContext>();
    let config_context = expect_context::<ConfigContext>();
    let ModalContext { modal } = expect_context::<ModalContext>();

    let background_group = Memo::new(move |_| config_context.config.get().background_group);

    let window_width = use_window_size().width;
    let is_greater_than_960 = Memo::new(move |_| window_width() > 960.0);
    let random_background = Memo::new(move |_| {
        let _ = is_greater_than_960.get();
        get_random_background(background_group.get(), window_width.get_untracked())
    });

    const HOME_ITEM: &NavItem = &NavItem {
        path: "/",
        icon: icondata::LuWallet,
    };
    const SWAP_ITEM: &NavItem = &NavItem {
        path: "/swap",
        icon: icondata::LuRefreshCw,
    };
    const HISTORY_ITEM: &NavItem = &NavItem {
        path: "/history",
        icon: icondata::LuHistory,
    };
    const EXPLORE_ITEM: &NavItem = &NavItem {
        path: "/explore",
        icon: icondata::LuCompass,
    };
    let nav_items = move || {
        let network = network.get();
        match &network {
            Network::Mainnet => {
                vec![HOME_ITEM, SWAP_ITEM, HISTORY_ITEM, EXPLORE_ITEM]
            }
            Network::Testnet => {
                vec![HOME_ITEM, HISTORY_ITEM]
            }
            // History comes from the Intear API
            Network::Localnet(_) if network.api_url().is_none() => vec![HOME_ITEM],
            Network::Localnet(_) => vec![HOME_ITEM, HISTORY_ITEM],
        }
    };

    let handle_touch_start = move |event: TouchEvent| {
        if let Some(touch) = event.touches().get(0) {
            let touch_x = touch.client_x() as f64;
            let touch_y = touch.client_y() as f64;
            set_touch_start_x(touch_x);
            set_touch_start_y(touch_y);
            set_initial_movement_direction(None);
            set_is_left_edge_swipe(touch_x <= left_edge_threshold());
        }
    };

    let handle_touch_move = move |event: TouchEvent| {
        if let Some(touch) = event.touches().get(0) {
            let touch_x = touch.client_x() as f64;
            let touch_y = touch.client_y() as f64;
            let delta_x = touch_x - touch_start_x.get();
            let delta_y = touch_y - touch_start_y.get();

            // Determine initial movement direction if not already set
            if initial_movement_direction.get().is_none() {
                let total_movement = (delta_x * delta_x + delta_y * delta_y).sqrt();
                if total_movement > 0.0 {
                    let direction = if delta_x.abs() > delta_y.abs() {
                        MovementDirection::Horizontal
                    } else {
                        MovementDirection::Vertical
                    };
                    set_initial_movement_direction(Some(direction));
                }
            }

            // If we've determined this is a horizontal swipe, prevent default vertical scrolling
            if initial_movement_direction.get() == Some(MovementDirection::Horizontal) {
                event.prevent_default();
            }

            // Handle left edge swipe for account selector
            if is_left_edge_swipe.get()
                && initial_movement_direction.get() == Some(MovementDirection::Horizontal)
            {
                set_account_selector_progress((delta_x / SWIPE_X_THRESHOLD_PX).clamp(0.0, 1.0));
            }
        }
    };

    let handle_touch_end = move |event: TouchEvent| {
        if let Some(touch) = event.changed_touches().get(0) {
            let touch_end_x = touch.client_x() as f64;
            let delta_x = touch_end_x - touch_start_x.get();

            // Handle left edge swipe for account selector
            if is_left_edge_swipe.get()
                && initial_movement_direction.get() == Some(MovementDirection::Horizontal)
            {
                if delta_x > SWIPE_X_THRESHOLD_PX {
                    set_account_selector_state(true);
                }
                set_account_selector_progress(0.0);
                set_is_left_edge_swipe(false);
            }
        }
        set_initial_movement_direction(None);
    };

    Effect::new(move |_| {
        let current_path = location.pathname.get();
        let prev = prev_path.get_untracked();

        // Skip animation for settings tab changes
        if current_path.starts_with("/settings") && prev.starts_with("/settings") {
            set_slide_direction("");
            set_prev_path(current_path);
            return;
        }

        if !prev.is_empty() {
            let current_index = nav_items()
                .iter()
                .position(|item| item.path == current_path.as_str());
            let prev_index = nav_items()
                .iter()
                .position(|item| item.path == prev.as_str());

            if current_index > prev_index {
                set_slide_direction("slide-in-enter");
            } else {
                set_slide_direction("slide-out-enter");
            }

            set_timeout(
                move || {
                    if current_index > prev_index {
                        set_slide_direction("slide-in");
                    } else {
                        set_slide_direction("slide-out");
                    }
                },
                Duration::from_millis(0),
            );
        } else {
            set_slide_direction("slide-in");
        }

        set_prev_path(current_path);
    });

    let scroll_container: NodeRef<Div> = NodeRef::<Div>::new();
    Effect::new(move |_| {
        location.pathname.track();
        if let Some(scroll_container) = scroll_container.get() {
            scroll_container.set_scroll_top(0);
        }
    });

    // The connect page gets the relayer ID that new users should create their account with
    let is_valid_without_account = Memo::new(move |_| {
        matches!(
            location.pathname.get().as_str(),
            "/auto-import-secret-key" | "/connect"
        )
    });
    // Pages are rebuilt only when the selected account changes, not on every accounts update
    // (e.g. re-decrypting the same accounts), otherwise in-progress pages lose their state
    let selected_account_id = Memo::new(move |_| accounts.read().selected_account_id.clone());

    view! {
        <ErrorBoundary fallback=|errors| {
            view! {
                <h1>{move || TranslationKey::ComponentsLayoutErrorBoundaryTitle.format(&[])}</h1>
                <p>{move || TranslationKey::ComponentsLayoutErrorBoundaryErrorsLabel.format(&[])}</p>
                <ul>
                    {move || {
                        errors
                            .get()
                            .into_iter()
                            .map(|(_, e)| view! { <li>{e.to_string()}</li> })
                            .collect_view()
                    }}
                </ul>
            }
        }>
            <div
                class="flex justify-center items-center h-svh lg:h-screen overflow-hidden overflow-y-hidden bg-black lg:bg-[linear-gradient(rgba(0,0,0,0.75),rgba(0,0,0,0.75)),var(--bg-image)] lg:bg-cover lg:bg-center lg:bg-no-repeat"
                style=move || format!("--bg-image: url('{}')", random_background.get())
            >
                <div
                    class="h-svh absolute top-0 lg:top-[30px] bottom-0 w-full lg:h-[calc(100%-60px)] lg:w-[600px] bg-neutral-950 lg:rounded-3xl transition-all duration-150 flex flex-col"
                    on:touchstart=handle_touch_start
                    on:touchmove=handle_touch_move
                    on:touchend=handle_touch_end
                >
                    <PasswordUnlockOverlay />
                    <TransactionQueueOverlay />
                    {move || {
                        match &*modal.read() {
                            Some(modal) => modal(),
                            _ => ().into_any(),
                        }
                    }}
                    <div class="p-2 sm:p-4">
                        <WalletHeader />
                    </div>
                    <div
                        node_ref=scroll_container
                        class="flex-1 overflow-y-auto overflow-x-hidden px-4 transition-all duration-100 *:min-h-full *:pb-4"
                    >
                        <div
                            class=move || {
                                format!("{} *:min-h-full *:flex-1 flex flex-col", slide_direction())
                            }
                            style="transform: translateX(var(--slide-transform)); opacity: var(--slide-opacity);"
                        >
                            {move || {
                                if selected_account_id.read().is_some()
                                    || is_valid_without_account()
                                {
                                    children()
                                } else {
                                    view! {
                                        <div class="flex items-center justify-center h-full">
                                            <div class="text-white text-2xl font-bold">
                                                {move || TranslationKey::ComponentsLayoutEmptyNoAccountSelected
                                                    .format(&[])}
                                            </div>
                                        </div>
                                    }
                                        .into_any()
                                }
                            }}
                        </div>
                    </div>
                    {move || {
                        let current_path = location.pathname.get();
                        if !current_path.starts_with("/settings/") && current_path != "/connect"
                            && current_path != "/send-transactions"
                            && current_path != "/sign-message"
                        {
                            view! {
                                <div
                                    class="flex bg-black lg:rounded-b-3xl transition-all duration-150 shadow-[0_-4px_8px_rgba(50,50,100,0.25)]"
                                    style=format!("height: {BOTTOM_NAV_HEIGHT_PX}px")
                                >
                                    <div
                                        class="absolute bg-neutral-700 transition-all duration-150"
                                        class:nav-indicator-first=move || {
                                            let current_index = nav_items()
                                                .iter()
                                                .position(|item| {
                                                    item.path == location.pathname.get().as_str()
                                                });
                                            current_index == Some(0)
                                        }
                                        class:nav-indicator-last=move || {
                                            let current_index = nav_items()
                                                .iter()
                                                .position(|item| {
                                                    item.path == location.pathname.get().as_str()
                                                });
                                            current_index == Some(nav_items().len() - 1)
                                        }
                                        style=move || {
                                            let current_index = nav_items()
                                                .iter()
                                                .position(|item| {
                                                    item.path == location.pathname.get().as_str()
                                                });
                                            if let Some(current_index) = current_index {
                                                format!(
                                                    "left: {}%; height: {BOTTOM_NAV_HEIGHT_PX}px; width: calc(100% / {})",
                                                    current_index as f64 * 100.0 / nav_items().len() as f64,
                                                    nav_items().len(),
                                                )
                                            } else {
                                                "opacity: 0".to_string()
                                            }
                                        }
                                    />
                                    {move || {
                                        nav_items()
                                            .iter()
                                            .copied()
                                            .map(|item| {
                                                view! {
                                                    <A
                                                        href=item.path
                                                        attr:class="flex flex-col items-center justify-center cursor-pointer z-10"
                                                        attr:style=format!(
                                                            "width: calc(100% / {}); {}",
                                                            nav_items().len(),
                                                            if location.pathname.get() == item.path {
                                                                "color: white"
                                                            } else {
                                                                "color: #808080"
                                                            },
                                                        )
                                                    >
                                                        <Icon icon=item.icon width="24" height="24" />
                                                    </A>
                                                }
                                            })
                                            .collect_view()
                                    }}
                                </div>
                            }
                                .into_any()
                        } else {
                            ().into_any()
                        }
                    }}
                </div>
            </div>
        </ErrorBoundary>
    }
}

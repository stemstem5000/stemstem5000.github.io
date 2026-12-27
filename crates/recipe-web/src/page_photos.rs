//! Photos of ingredients and preparation, e.g. a page of a cookbook: shown in
//! full below the text, opened large to read, and chosen in the editor.

use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use recipes::photos::MAX_PAGE_PHOTOS;
use spaces_core::lang::tr;
use spaces_core::trf;
use wasm_bindgen::JsCast;

use crate::photos::{PhotoContext, PhotoState, photo_state, remember_photo, shrink_page};

/// One photo; a click opens it large.
#[component]
fn PagePhoto(id: String, label: &'static str) -> impl IntoView {
    let source = expect_context::<PhotoContext>();
    let open = RwSignal::new(false);
    let state = Memo::new(move |_| photo_state(&id, source.get_value()).get());
    let content = move || match state.get() {
        PhotoState::Ready(url) => view! { <img src=url alt=trf!("Foto: {label}", "Photo: {label}") /> }.into_any(),
        PhotoState::Loading => tr("Lade Foto …", "Loading photo …").into_any(),
        _ => tr("Foto nicht gefunden", "Photo not found").into_any(),
    };
    let viewer = move || match (open.get(), state.get()) {
        (true, PhotoState::Ready(url)) => Some(view! { <PhotoViewer url label on_close=move || open.set(false) /> }),
        _ => None,
    };
    view! {
        <button type="button" class="page-photo" aria-label=trf!("Foto gross zeigen: {label}", "Enlarge photo: {label}")
            on:click=move |_| open.set(true)>{content}</button>
        {viewer}
    }
}

/// A photo over the whole screen. A tap enlarges it around that point, so small print can be read; another tap fits it again.
#[component]
fn PhotoViewer(url: String, label: &'static str, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let dialog = NodeRef::<html::Dialog>::new();
    let scroll = NodeRef::<html::Div>::new();
    let zoomed = RwSignal::new(false);
    Effect::new(move |_| {
        if let Some(dialog) = dialog.get()
            && !dialog.open()
        {
            let _ = dialog.show_modal();
            let _ = dialog.focus();
        }
    });
    let toggle = move |ev: web_sys::MouseEvent| {
        let Some(image) = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) else { return };
        let part = |at: i32, size: i32| f64::from(at) / f64::from(size.max(1));
        let (x, y) = (part(ev.offset_x(), image.client_width()), part(ev.offset_y(), image.client_height()));
        zoomed.update(|z| *z = !*z);
        // Once the new size is laid out, the tapped point goes to the middle.
        request_animation_frame(move || {
            let Some(area) = scroll.try_get_untracked().flatten() else { return };
            let middle = |part: f64, full: i32, seen: i32| (part * f64::from(full) - f64::from(seen) / 2.0) as i32;
            area.set_scroll_left(middle(x, area.scroll_width(), area.client_width()));
            area.set_scroll_top(middle(y, area.scroll_height(), area.client_height()));
        });
    };
    view! {
        <dialog node_ref=dialog class="photo-viewer" tabindex="-1" aria-label=trf!("Foto: {label}", "Photo: {label}")
            on:cancel=move |ev: web_sys::Event| { ev.prevent_default(); on_close.run(()); }>
            <div node_ref=scroll class="photo-viewer__scroll" class:photo-viewer__scroll--zoomed=move || zoomed.get()>
                <img src=url alt=trf!("Foto: {label}", "Photo: {label}") on:click=toggle />
            </div>
            <CloseButton label=tr("Foto schliessen", "Close photo") on_close />
        </dialog>
    }
}

/// The photos of one part of a recipe, for reading; nothing if there are none.
#[component]
pub fn PagePhotos(ids: Vec<String>, label: &'static str) -> impl IntoView {
    (!ids.is_empty()).then(|| {
        let photos = ids.into_iter().map(|id| view! { <PagePhoto id label /> }).collect_view();
        view! { <div class="page-photos">{photos}</div> }
    })
}

/// What the editor does to a list of photos. Applied to the list as it is then, as storing a photo takes a while.
pub enum PhotoChange {
    Add(String),
    Remove(String),
}

impl PhotoChange {
    pub fn apply(self, photos: &mut Vec<String>) {
        match self {
            PhotoChange::Add(id) => photos.push(id),
            PhotoChange::Remove(id) => photos.retain(|p| *p != id),
        }
    }
}

/// Below a text field in the editor: photos instead of the text, or next to it.
#[component]
pub fn PagePhotosField(
    #[prop(into)] photos: Signal<Vec<String>>,
    on_change: impl Fn(PhotoChange) + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let source = expect_context::<PhotoContext>();
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let count = move || photos.with(Vec::len);
    let add = on_change.clone();
    let choose = move |ev: leptos::ev::Event| {
        let Some(input) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return };
        let mut files: Vec<web_sys::File> =
            input.files().map(|list| (0..list.length()).filter_map(|i| list.get(i)).collect()).unwrap_or_default();
        input.set_value("");
        if files.is_empty() {
            return;
        }
        let free = MAX_PAGE_PHOTOS.saturating_sub(photos.with_untracked(Vec::len));
        error.set((files.len() > free).then(|| {
            trf!(
                "Höchstens {MAX_PAGE_PHOTOS} Fotos; die übrigen fehlen.",
                "At most {MAX_PAGE_PHOTOS} photos; the others are missing."
            )
        }));
        files.truncate(free);
        let (source, add) = (source.get_value(), add.clone());
        busy.set(true);
        spawn_local(async move {
            // One after the other, so they stay in the chosen order.
            for file in files {
                let stored = async {
                    let data_url = shrink_page(&file).await?;
                    let id = source.add(&data_url).await?;
                    remember_photo(&id, &data_url);
                    Ok::<_, String>(id)
                }
                .await;
                match stored {
                    Ok(id) => add(PhotoChange::Add(id)),
                    Err(message) => {
                        let _ = error.try_set(Some(message));
                        break;
                    }
                }
            }
            // The editor may be closed by now.
            let _ = busy.try_set(false);
        });
    };
    let thumb = move |id: String| {
        let on_change = on_change.clone();
        let shown = id.clone();
        view! {
            <div class="page-thumb">
                <PagePhoto id=shown label=tr("Rezept", "Recipe") />
                <button type="button" class="page-thumb__remove" aria-label=tr("Foto entfernen", "Remove photo") title=tr("Foto entfernen", "Remove photo")
                    on:click=move |_| on_change(PhotoChange::Remove(id.clone()))>"✕"</button>
            </div>
        }
    };
    view! {
        <div class="page-thumbs">
            <For each=move || photos.get() key=|id| id.clone() children=thumb />
            <Show when=move || { count() < MAX_PAGE_PHOTOS }>
                <label class="button" class:button--disabled=move || busy.get()>
                    {move || if busy.get() { tr("Wird gespeichert …", "Saving …") } else if count() == 0 { tr("📷 Foto statt Text …", "📷 Photo instead of text …") } else { tr("📷 Weiteres Foto …", "📷 Another photo …") }}
                    <input type="file" accept="image/*" multiple class="visually-hidden" disabled=move || busy.get() on:change=choose.clone() />
                </label>
            </Show>
        </div>
        {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
    }
}

/// The ✕ in the upper right corner of a dialog; `plain` where no photo is behind it.
#[component]
pub fn CloseButton(
    label: &'static str,
    #[prop(optional)] plain: bool,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    view! {
        <button type="button" class="modal__close" class:modal__close--plain=plain aria-label=label
            on:click=move |_| on_close.run(())>"✕"</button>
    }
}

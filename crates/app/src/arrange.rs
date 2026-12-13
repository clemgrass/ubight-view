//! El orden manual y el archivado (#35): lo que el usuario acomoda en la
//! bandeja. Va al estado (`$XDG_STATE_HOME`, 0006 y 0015), no a la config.
//!
//! - Orden: una lista de ids por pestaña. Lo guardado ocupa los lugares que
//!   ocupa en el orden por defecto, en el orden guardado; lo nuevo queda en
//!   su lugar por defecto.
//! - Archivado: una marca por pieza. La pieza se esconde mientras su
//!   actividad sea igual o anterior a la marca, y vuelve sola con actividad
//!   posterior (Octobox).
//! - Alertas vistas (#74): elegir una alerta la marca como vista y deja de
//!   ser nueva en "Te necesita". La que se acaba de ver queda retenida en la
//!   lista hasta elegir otra fila.
//!
//! Specs: `docs/superpowers/specs/2026-12-13-orden-archivado-design.md` y
//! `docs/superpowers/specs/2026-12-13-alerta-vista-design.md`.

use std::path::{Path, PathBuf};

use domain::{ItemRef, ServiceId, Timestamp};

use crate::Snapshot;
use crate::config::Saved;
use crate::tabs::Tab;

/// Hacia dónde se mueve una fila.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shift {
    /// Justo antes de la fila visible de arriba.
    Up,
    /// Justo después de la fila visible de abajo.
    Down,
}

/// Si `tab` archiva: solo las pestañas con fecha de actividad. Agrupaciones
/// y Seguridad no la tienen en el modelo neutral; archivarlas las escondería
/// hasta desarchivar a mano, que no es la regla de Octobox.
pub fn archives(tab: Tab) -> bool {
    matches!(tab, Tab::Tickets | Tab::PullRequests | Tab::Checks)
}

/// La última actividad de una pieza que se puede archivar: un ticket, un PR
/// o una corrida de CI. `None` si no está en los datos o no tiene fecha.
pub(crate) fn activity(s: &Snapshot, id: &ItemRef) -> Option<Timestamp> {
    s.tickets
        .iter()
        .find(|t| &t.id == id)
        .map(|t| t.updated_at)
        .or_else(|| {
            s.pull_requests
                .iter()
                .find(|p| &p.id == id)
                .map(|p| p.updated_at)
        })
        .or_else(|| s.checks.iter().find(|c| &c.id == id).map(|c| c.updated_at))
}

/// El orden manual de cada pestaña, lo archivado y las alertas vistas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arrangement {
    /// La lista completa de cada pestaña que se movió, de arriba a abajo.
    orders: Vec<(Tab, Vec<ItemRef>)>,
    /// Cada pieza archivada y su marca.
    archived: Vec<(ItemRef, Timestamp)>,
    /// Las alertas vistas, en el orden en que se vieron (#74).
    seen: Vec<ItemRef>,
    /// La alerta que se vio al elegirla: sigue en la lista de "Te necesita"
    /// hasta elegir otra fila. Es de la sesión: no se guarda.
    held: Option<ItemRef>,
}

impl Arrangement {
    /// El orden de `tab` sobre `default`, su orden por defecto. Lo guardado
    /// ocupa los lugares que ocupa en `default`, en el orden guardado. Lo
    /// que no está guardado queda en su lugar. Un id guardado que no está en
    /// `default` no ocupa lugar.
    pub fn order(&self, tab: Tab, default: &[ItemRef]) -> Vec<ItemRef> {
        let Some(saved) = self.saved(tab) else {
            return default.to_vec();
        };
        let in_default: Vec<&ItemRef> = saved.iter().filter(|id| default.contains(id)).collect();
        let mut queue = in_default.iter();
        default
            .iter()
            .map(|id| {
                if saved.contains(id) {
                    // Hay tantos lugares guardados como ids guardados que
                    // están en `default`: la cola no se acaba antes.
                    queue
                        .next()
                        .map_or_else(|| id.clone(), |&next| next.clone())
                } else {
                    id.clone()
                }
            })
            .collect()
    }

    /// La lista guardada de `tab`, si se movió algo.
    fn saved(&self, tab: Tab) -> Option<&[ItemRef]> {
        self.orders
            .iter()
            .find(|(t, _)| *t == tab)
            .map(|(_, ids)| ids.as_slice())
    }

    /// Mueve `id` en `tab`: arriba lo pone justo antes de la fila de
    /// `visible` que tiene encima; abajo, justo después de la de abajo. El
    /// lugar se cambia en el orden completo (`default` ordenado), así que
    /// mover en una lista filtrada mueve en todas. Guarda el orden completo.
    /// `false` si `id` no está en `visible` o ya está en el borde.
    pub fn shift(
        &mut self,
        tab: Tab,
        default: &[ItemRef],
        visible: &[ItemRef],
        id: &ItemRef,
        shift: Shift,
    ) -> bool {
        let Some(here) = visible.iter().position(|v| v == id) else {
            return false;
        };
        let neighbor = match shift {
            Shift::Up => here.checked_sub(1).and_then(|i| visible.get(i)),
            Shift::Down => visible.get(here + 1),
        };
        let Some(neighbor) = neighbor else {
            return false;
        };
        let mut order = self.order(tab, default);
        let Some(from) = order.iter().position(|o| o == id) else {
            return false;
        };
        let moved = order.remove(from);
        let Some(at) = order.iter().position(|o| o == neighbor) else {
            return false;
        };
        let at = match shift {
            Shift::Up => at,
            Shift::Down => at + 1,
        };
        order.insert(at, moved);
        self.keep_closed(tab, default, &mut order);
        self.orders.retain(|(t, _)| *t != tab);
        self.orders.push((tab, order));
        true
    }

    /// Devuelve a `order` los ids guardados de `tab` que no están en
    /// `default`: una pieza cerrada que se reabre recupera su lugar. Cada uno
    /// va justo después del que tenía antes en lo guardado, o primero si no
    /// tenía ninguno. Los que no están en los datos los saca la poda al
    /// guardar.
    fn keep_closed(&self, tab: Tab, default: &[ItemRef], order: &mut Vec<ItemRef>) {
        let Some(saved) = self.saved(tab) else {
            return;
        };
        for (i, id) in saved.iter().enumerate() {
            if default.contains(id) || order.contains(id) {
                continue;
            }
            let at = saved[..i]
                .iter()
                .rev()
                .find_map(|before| order.iter().position(|o| o == before))
                .map_or(0, |p| p + 1);
            order.insert(at, id.clone());
        }
    }

    /// La marca de `id`, si está archivado.
    pub fn archived_at(&self, id: &ItemRef) -> Option<Timestamp> {
        self.archived
            .iter()
            .find(|(archived, _)| archived == id)
            .map(|&(_, at)| at)
    }

    /// Si `id`, con su última actividad en `activity`, se esconde: está
    /// archivado y no tuvo actividad después de la marca.
    pub fn hides(&self, id: &ItemRef, activity: Timestamp) -> bool {
        self.archived_at(id).is_some_and(|at| activity <= at)
    }

    /// Archiva `id` con el reloj `now`. Si su última actividad es posterior
    /// (el reloj local va atrasado), la marca es la actividad: si no, volvería
    /// al tiro. Reemplaza una marca vieja. `false` si nada cambió.
    pub fn archive(&mut self, id: &ItemRef, now: Timestamp, activity: Timestamp) -> bool {
        let at = now.max(activity);
        if self.archived_at(id) == Some(at) {
            return false;
        }
        self.archived.retain(|(archived, _)| archived != id);
        self.archived.push((id.clone(), at));
        true
    }

    /// Desarchiva `id`. `false` si no estaba archivado.
    pub fn unarchive(&mut self, id: &ItemRef) -> bool {
        let before = self.archived.len();
        self.archived.retain(|(archived, _)| archived != id);
        self.archived.len() != before
    }

    /// Borra la marca de lo que volvió: lo que en `snapshot` tiene actividad
    /// posterior a su marca. `true` si borró alguna.
    pub fn expire(&mut self, snapshot: &Snapshot) -> bool {
        let before = self.archived.len();
        self.archived
            .retain(|(id, at)| activity(snapshot, id).is_none_or(|activity| activity <= *at));
        self.archived.len() != before
    }

    /// Las alertas vistas: lo que recibe la regla de `domain`.
    pub fn seen(&self) -> &[ItemRef] {
        &self.seen
    }

    /// Si `id` es la alerta retenida: se vio al elegirla y sigue elegida.
    pub fn holds(&self, id: &ItemRef) -> bool {
        self.held.as_ref() == Some(id)
    }

    /// Elegir la fila `id` (#74). Una fila distinta suelta la alerta
    /// retenida. Si `id` es una alerta (`alert`) que no estaba vista, queda
    /// vista y retenida. `true` si la marcó: hay que guardarla.
    pub fn choose(&mut self, id: &ItemRef, alert: bool) -> bool {
        if !self.holds(id) {
            self.held = None;
        }
        if !alert || self.seen.contains(id) {
            return false;
        }
        self.seen.push(id.clone());
        self.held = Some(id.clone());
        true
    }

    /// Quita del orden, de lo archivado y de lo visto los ids que no están
    /// en `snapshot`. Se llama al guardar, nunca al abrir: sin caché los
    /// datos están vacíos y lo borraría todo. `true` si quitó alguno.
    pub fn prune(&mut self, snapshot: &Snapshot) -> bool {
        let before = self.clone();
        for (tab, ids) in &mut self.orders {
            let present = present(*tab, snapshot);
            ids.retain(|id| present.contains(&id));
        }
        self.orders.retain(|(_, ids)| !ids.is_empty());
        self.archived
            .retain(|(id, _)| activity(snapshot, id).is_some());
        let alerts = present(Tab::Security, snapshot);
        self.seen.retain(|id| alerts.contains(&id));
        *self != before
    }

    /// Desde el estado guardado.
    pub fn from_state(state: store::State) -> Self {
        let store::Order {
            tickets,
            pull_requests,
            groupings,
            checks,
            security,
        } = state.order;
        let orders = [
            (Tab::Tickets, tickets),
            (Tab::PullRequests, pull_requests),
            (Tab::Groupings, groupings),
            (Tab::Checks, checks),
            (Tab::Security, security),
        ]
        .into_iter()
        .filter(|(_, items)| !items.is_empty())
        .map(|(tab, items)| {
            let mut ids: Vec<ItemRef> = Vec::with_capacity(items.len());
            for item in items {
                let id = item_ref(item);
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            (tab, ids)
        })
        .collect();
        let mut archived: Vec<(ItemRef, Timestamp)> = Vec::with_capacity(state.archived.len());
        for mark in state.archived {
            let id = item_ref(mark.item);
            if !archived.iter().any(|(a, _)| a == &id) {
                archived.push((id, Timestamp::from_unix_seconds(mark.at)));
            }
        }
        let mut seen: Vec<ItemRef> = Vec::with_capacity(state.seen_alerts.len());
        for item in state.seen_alerts {
            let id = item_ref(item);
            if !seen.contains(&id) {
                seen.push(id);
            }
        }
        Self {
            orders,
            archived,
            seen,
            held: None,
        }
    }

    /// Escribe el orden, lo archivado y lo visto en `state`. Lo demás del
    /// estado queda. La alerta retenida no se escribe.
    pub fn write(&self, state: &mut store::State) {
        let items = |tab: Tab| -> Vec<store::Item> {
            self.saved(tab)
                .unwrap_or_default()
                .iter()
                .map(store_item)
                .collect()
        };
        state.order = store::Order {
            tickets: items(Tab::Tickets),
            pull_requests: items(Tab::PullRequests),
            groupings: items(Tab::Groupings),
            checks: items(Tab::Checks),
            security: items(Tab::Security),
        };
        state.archived = self
            .archived
            .iter()
            .map(|(id, at)| store::Archived {
                item: store_item(id),
                at: at.unix_seconds(),
            })
            .collect();
        state.seen_alerts = self.seen.iter().map(store_item).collect();
    }
}

/// Los ids de las piezas de `tab` en `snapshot`, abiertas o no.
fn present(tab: Tab, s: &Snapshot) -> Vec<&ItemRef> {
    match tab {
        Tab::Tickets => s.tickets.iter().map(|t| &t.id).collect(),
        Tab::PullRequests => s.pull_requests.iter().map(|p| &p.id).collect(),
        Tab::Groupings => s.groupings.iter().map(|g| &g.id).collect(),
        Tab::Checks => s.checks.iter().map(|c| &c.id).collect(),
        Tab::Security => s.alerts.iter().map(|a| &a.id).collect(),
    }
}

fn item_ref(item: store::Item) -> ItemRef {
    ItemRef::new(ServiceId::new(item.service), item.id)
}

fn store_item(id: &ItemRef) -> store::Item {
    store::Item {
        service: id.service.as_str().to_owned(),
        id: id.id.clone(),
    }
}

/// Dónde se guarda el `Arrangement`: `state.json`, o solo en memoria en
/// `--demo` y sin HOME. Como `Settings` con la config (#34): cada guardado
/// relee el archivo bajo el lock y aplica solo el cambio puntual (el orden
/// de una pestaña, la marca de una pieza o una alerta vista). Así dos
/// instancias abiertas no deshacen lo que hizo la otra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateFile {
    path: Option<PathBuf>,
    /// Lo que falta escribir: lo del último cambio y lo de los que fallaron.
    pending: Pending,
    /// El aviso del último guardado que falló.
    notice: Option<String>,
}

/// Los cambios que todavía no están en el archivo. Cada uno guarda el
/// último valor de su parte.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Pending {
    /// El orden completo de cada pestaña que se movió. Vacío: sin orden.
    orders: Vec<(Tab, Vec<ItemRef>)>,
    /// La marca de cada pieza que se archivó (`Some`) o desarchivó (`None`).
    marks: Vec<(ItemRef, Option<Timestamp>)>,
    /// Las alertas que se vieron. Lo visto solo se suma.
    seen: Vec<ItemRef>,
}

impl Pending {
    fn order(&mut self, tab: Tab, ids: Vec<ItemRef>) {
        self.orders.retain(|(t, _)| *t != tab);
        self.orders.push((tab, ids));
    }

    fn mark(&mut self, id: &ItemRef, at: Option<Timestamp>) {
        self.marks.retain(|(m, _)| m != id);
        self.marks.push((id.clone(), at));
    }

    fn see(&mut self, id: &ItemRef) {
        if !self.seen.contains(id) {
            self.seen.push(id.clone());
        }
    }

    /// Aplica los cambios sobre `current`, lo que dice el archivo.
    fn apply(&self, current: &mut Arrangement) {
        for (tab, ids) in &self.orders {
            current.orders.retain(|(t, _)| t != tab);
            if !ids.is_empty() {
                current.orders.push((*tab, ids.clone()));
            }
        }
        for (id, at) in &self.marks {
            current.archived.retain(|(archived, _)| archived != id);
            if let Some(at) = at {
                current.archived.push((id.clone(), *at));
            }
        }
        for id in &self.seen {
            if !current.seen.contains(id) {
                current.seen.push(id.clone());
            }
        }
    }
}

/// El aviso de un guardado del estado que falló. Corto y sin la ruta.
pub const SAVE_FAILED: &str = "No se pudo guardar el orden, el archivado y las alertas vistas. \
     El cambio dura hasta que cierres la app.";

impl StateFile {
    /// Guarda en `path`, el `state.json` de la carpeta del estado.
    pub fn file(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            pending: Pending::default(),
            notice: None,
        }
    }

    /// Nunca guarda: `--demo` o sin HOME.
    pub fn memory() -> Self {
        Self {
            path: None,
            pending: Pending::default(),
            notice: None,
        }
    }

    /// Si los cambios llegan al archivo.
    pub fn saves(&self) -> bool {
        self.path.is_some()
    }

    /// El aviso del último guardado que falló.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Guarda el orden de `tab` como está en `arrangement`, después de
    /// moverlo.
    pub fn save_order(
        &mut self,
        tab: Tab,
        arrangement: &Arrangement,
        snapshot: &Snapshot,
    ) -> Saved {
        self.pending
            .order(tab, arrangement.saved(tab).unwrap_or_default().to_vec());
        self.save(snapshot)
    }

    /// Guarda la marca de `id` como está en `arrangement`, después de
    /// archivarlo o desarchivarlo.
    pub fn save_mark(
        &mut self,
        id: &ItemRef,
        arrangement: &Arrangement,
        snapshot: &Snapshot,
    ) -> Saved {
        self.pending.mark(id, arrangement.archived_at(id));
        self.save(snapshot)
    }

    /// Guarda que se vio la alerta `id` (#74).
    pub fn save_seen(&mut self, id: &ItemRef, snapshot: &Snapshot) -> Saved {
        self.pending.see(id);
        self.save(snapshot)
    }

    /// Relee el archivo, le aplica lo pendiente, lo poda con `snapshot` y lo
    /// escribe si cambió. Si sale bien, no queda nada pendiente ni aviso. Un
    /// error deja el aviso; el cambio sigue en memoria y en lo pendiente, y
    /// el próximo guardado lo vuelve a intentar.
    fn save(&mut self, snapshot: &Snapshot) -> Saved {
        let Some(path) = &self.path else {
            self.pending = Pending::default();
            return Saved::InMemory;
        };
        let pending = &self.pending;
        let result = store::update_state(path, |state| {
            let mut current = Arrangement::from_state(state.clone());
            pending.apply(&mut current);
            current.prune(snapshot);
            current.write(state);
        });
        match result {
            Ok(written) => {
                self.pending = Pending::default();
                self.notice = None;
                if written {
                    Saved::Written
                } else {
                    Saved::Unchanged
                }
            }
            Err(_) => {
                self.notice = Some(SAVE_FAILED.to_owned());
                Saved::Failed
            }
        }
    }
}

/// Lee el orden y lo archivado de la carpeta del estado `dir`. Sin archivo,
/// o con uno descartado, vacío: el estado es desechable (0015). No crea
/// nada.
pub fn load(dir: &Path) -> Arrangement {
    match store::load_state(&dir.join(store::STATE_FILE)) {
        store::Loaded::Found(state) => Arrangement::from_state(state),
        store::Loaded::Missing | store::Loaded::Discarded(_) => Arrangement::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    fn id(name: &str) -> ItemRef {
        ItemRef::new(ServiceId::new("github"), name)
    }

    fn ids(names: &[&str]) -> Vec<ItemRef> {
        names.iter().map(|n| id(n)).collect()
    }

    fn names(ids: &[ItemRef]) -> Vec<&str> {
        ids.iter().map(|i| i.id.as_str()).collect()
    }

    fn at(seconds: i64) -> Timestamp {
        Timestamp::from_unix_seconds(seconds)
    }

    /// Un arreglo con `saved` como orden de Tickets.
    fn saved(saved: &[&str]) -> Arrangement {
        Arrangement {
            orders: vec![(Tab::Tickets, ids(saved))],
            ..Arrangement::default()
        }
    }

    // --- Orden ---

    #[test]
    fn without_a_saved_order_the_default_stays() {
        let order = Arrangement::default().order(Tab::Tickets, &ids(&["a", "b", "c"]));

        assert_eq!(names(&order), ["a", "b", "c"]);
    }

    #[test]
    fn the_saved_order_fills_the_places_of_its_pieces() {
        let order = saved(&["c", "a", "b"]).order(Tab::Tickets, &ids(&["a", "b", "c"]));

        assert_eq!(names(&order), ["c", "a", "b"]);
    }

    #[test]
    fn a_new_piece_keeps_its_default_place() {
        // Lo nuevo va primero por defecto: queda primero.
        let first = saved(&["c", "a", "b"]).order(Tab::Tickets, &ids(&["n", "a", "b", "c"]));
        // Por defecto en medio: queda en medio.
        let middle = saved(&["c", "a", "b"]).order(Tab::Tickets, &ids(&["a", "n", "b", "c"]));

        assert_eq!(names(&first), ["n", "c", "a", "b"]);
        assert_eq!(names(&middle), ["c", "n", "a", "b"]);
    }

    #[test]
    fn a_saved_piece_that_is_gone_takes_no_place() {
        let order = saved(&["c", "x", "a", "b"]).order(Tab::Tickets, &ids(&["a", "b", "c"]));

        assert_eq!(names(&order), ["c", "a", "b"]);
    }

    #[test]
    fn the_order_of_one_tab_does_not_touch_another() {
        let order = saved(&["c", "a", "b"]).order(Tab::PullRequests, &ids(&["a", "b", "c"]));

        assert_eq!(names(&order), ["a", "b", "c"]);
    }

    // --- Mover ---

    #[test]
    fn up_puts_it_before_the_one_above_and_saves_the_whole_order() {
        let mut arrangement = Arrangement::default();
        let all = ids(&["a", "b", "c", "d"]);

        assert!(arrangement.shift(Tab::Tickets, &all, &all, &id("c"), Shift::Up));

        assert_eq!(
            names(&arrangement.order(Tab::Tickets, &all)),
            ["a", "c", "b", "d"]
        );
        assert_eq!(arrangement, saved(&["a", "c", "b", "d"]));
    }

    #[test]
    fn down_puts_it_after_the_one_below() {
        let mut arrangement = Arrangement::default();
        let all = ids(&["a", "b", "c", "d"]);

        assert!(arrangement.shift(Tab::Tickets, &all, &all, &id("a"), Shift::Down));

        assert_eq!(
            names(&arrangement.order(Tab::Tickets, &all)),
            ["b", "a", "c", "d"]
        );
    }

    #[test]
    fn in_a_filtered_list_up_jumps_over_the_hidden_ones() {
        // La vista muestra a, c y e: subir e lo deja justo antes de c, por
        // encima de d, que no se ve.
        let mut arrangement = Arrangement::default();
        let all = ids(&["a", "b", "c", "d", "e"]);
        let visible = ids(&["a", "c", "e"]);

        assert!(arrangement.shift(Tab::Tickets, &all, &visible, &id("e"), Shift::Up));

        assert_eq!(
            names(&arrangement.order(Tab::Tickets, &all)),
            ["a", "b", "e", "c", "d"]
        );
    }

    #[test]
    fn in_a_filtered_list_down_jumps_over_the_hidden_ones() {
        let mut arrangement = Arrangement::default();
        let all = ids(&["a", "b", "c", "d", "e"]);
        let visible = ids(&["a", "c", "e"]);

        assert!(arrangement.shift(Tab::Tickets, &all, &visible, &id("a"), Shift::Down));

        assert_eq!(
            names(&arrangement.order(Tab::Tickets, &all)),
            ["b", "c", "a", "d", "e"]
        );
    }

    #[test]
    fn shifting_builds_on_the_saved_order() {
        let mut arrangement = saved(&["c", "a", "b"]);
        let all = ids(&["a", "b", "c"]);

        assert!(arrangement.shift(
            Tab::Tickets,
            &all,
            &ids(&["c", "a", "b"]),
            &id("b"),
            Shift::Up
        ));

        assert_eq!(
            names(&arrangement.order(Tab::Tickets, &all)),
            ["c", "b", "a"]
        );
    }

    #[test]
    fn shifting_keeps_the_place_of_saved_pieces_that_are_not_open() {
        let mut arrangement = Arrangement::default();
        let with_t = ids(&["a", "b", "t", "c"]);
        let without_t = ids(&["a", "b", "c"]);

        // T sube sobre b. Después se cierra y c sube sobre b.
        assert!(arrangement.shift(Tab::Tickets, &with_t, &with_t, &id("t"), Shift::Up));
        assert!(arrangement.shift(Tab::Tickets, &without_t, &without_t, &id("c"), Shift::Up));
        assert_eq!(
            names(&arrangement.order(Tab::Tickets, &without_t)),
            ["a", "c", "b"]
        );

        // T se reabre: vuelve justo después de a, donde la dejó el usuario.
        assert_eq!(
            names(&arrangement.order(Tab::Tickets, &with_t)),
            ["a", "t", "c", "b"]
        );
    }

    #[test]
    fn saved_pieces_that_are_not_open_keep_their_order_among_them() {
        // x e y no están abiertas y van seguidas: siguen seguidas, en orden.
        let mut arrangement = saved(&["x", "y", "a", "b"]);
        let open = ids(&["a", "b"]);

        assert!(arrangement.shift(Tab::Tickets, &open, &open, &id("b"), Shift::Up));

        assert_eq!(arrangement, saved(&["x", "y", "b", "a"]));
    }

    #[test]
    fn at_the_edges_nothing_moves() {
        let mut arrangement = Arrangement::default();
        let all = ids(&["a", "b", "c"]);

        assert!(!arrangement.shift(Tab::Tickets, &all, &all, &id("a"), Shift::Up));
        assert!(!arrangement.shift(Tab::Tickets, &all, &all, &id("c"), Shift::Down));
        assert_eq!(arrangement, Arrangement::default(), "no guarda nada");
    }

    #[test]
    fn a_piece_that_is_not_visible_does_not_move() {
        let mut arrangement = Arrangement::default();
        let all = ids(&["a", "b", "c"]);

        assert!(!arrangement.shift(Tab::Tickets, &all, &ids(&["a", "b"]), &id("c"), Shift::Up));
        assert!(!arrangement.shift(Tab::Tickets, &all, &all, &id("x"), Shift::Up));
        assert_eq!(arrangement, Arrangement::default());
    }

    // --- Archivado (reloj inyectado) ---

    #[test]
    fn archived_hides_until_activity_after_the_mark() {
        let mut arrangement = Arrangement::default();

        assert!(arrangement.archive(&id("a"), at(1_000), at(400)));

        assert_eq!(arrangement.archived_at(&id("a")), Some(at(1_000)));
        assert!(
            arrangement.hides(&id("a"), at(400)),
            "la actividad de antes"
        );
        assert!(arrangement.hides(&id("a"), at(1_000)), "justo en la marca");
        assert!(
            !arrangement.hides(&id("a"), at(1_001)),
            "un segundo después vuelve"
        );
    }

    #[test]
    fn what_is_not_archived_is_not_hidden() {
        let mut arrangement = Arrangement::default();
        arrangement.archive(&id("a"), at(1_000), at(400));

        assert!(!arrangement.hides(&id("b"), at(400)));
        assert_eq!(arrangement.archived_at(&id("b")), None);
    }

    #[test]
    fn with_the_clock_behind_the_mark_is_the_activity() {
        // El servicio dice que cambió a las 2000 y el reloj local marca 1000:
        // con la marca en 1000 volvería al tiro.
        let mut arrangement = Arrangement::default();

        arrangement.archive(&id("a"), at(1_000), at(2_000));

        assert_eq!(arrangement.archived_at(&id("a")), Some(at(2_000)));
        assert!(arrangement.hides(&id("a"), at(2_000)));
        assert!(!arrangement.hides(&id("a"), at(2_001)));
    }

    #[test]
    fn archiving_again_replaces_the_mark_and_the_same_mark_changes_nothing() {
        let mut arrangement = Arrangement::default();
        arrangement.archive(&id("a"), at(1_000), at(400));

        assert!(!arrangement.archive(&id("a"), at(1_000), at(400)));
        assert!(arrangement.archive(&id("a"), at(3_000), at(2_000)));

        assert_eq!(arrangement.archived_at(&id("a")), Some(at(3_000)));
        assert_eq!(arrangement.archived.len(), 1);
    }

    #[test]
    fn unarchive_removes_the_mark() {
        let mut arrangement = Arrangement::default();
        arrangement.archive(&id("a"), at(1_000), at(400));

        assert!(arrangement.unarchive(&id("a")));
        assert!(!arrangement.unarchive(&id("a")), "ya no estaba");
        assert!(!arrangement.hides(&id("a"), at(400)));
    }

    /// Un ticket y un PR del demo, con su actividad.
    fn demo_pieces() -> (Snapshot, ItemRef, Timestamp, ItemRef, Timestamp) {
        let s = demo::snapshot();
        let (ticket, ticket_at) = (s.tickets[0].id.clone(), s.tickets[0].updated_at);
        let (pr, pr_at) = (s.pull_requests[0].id.clone(), s.pull_requests[0].updated_at);
        (s, ticket, ticket_at, pr, pr_at)
    }

    #[test]
    fn expire_removes_only_what_came_back() {
        let (mut s, ticket, ticket_at, pr, pr_at) = demo_pieces();
        let mut arrangement = Arrangement::default();
        arrangement.archive(&ticket, demo::now(), ticket_at);
        arrangement.archive(&pr, demo::now(), pr_at);
        // El ticket tiene actividad nueva; el PR no.
        s.tickets[0].updated_at = at(demo::now().unix_seconds() + 1);

        assert!(arrangement.expire(&s));

        assert_eq!(arrangement.archived_at(&ticket), None);
        assert_eq!(arrangement.archived_at(&pr), Some(demo::now()));
        assert!(!arrangement.expire(&s), "la segunda vez no hay nada");
    }

    #[test]
    fn expire_keeps_marks_of_pieces_that_are_not_in_the_data() {
        let mut arrangement = Arrangement::default();
        arrangement.archive(&id("x"), at(1_000), at(400));

        assert!(!arrangement.expire(&Snapshot::default()));
        assert_eq!(arrangement.archived_at(&id("x")), Some(at(1_000)));
    }

    #[test]
    fn prune_removes_ids_that_are_not_in_the_data() {
        let (s, ticket, ticket_at, _, _) = demo_pieces();
        let mut arrangement = saved(&["fuera#1", &ticket.id]);
        arrangement.archive(&ticket, demo::now(), ticket_at);
        arrangement.archive(&id("fuera#2"), demo::now(), at(0));

        assert!(arrangement.prune(&s));

        assert_eq!(
            arrangement.orders,
            vec![(Tab::Tickets, vec![ticket.clone()])]
        );
        assert_eq!(arrangement.archived, vec![(ticket, demo::now())]);
        assert!(!arrangement.prune(&s), "la segunda vez no hay nada");
    }

    #[test]
    fn the_activity_comes_from_tickets_pull_requests_and_checks() {
        let s = demo::snapshot();

        assert_eq!(
            activity(&s, &s.tickets[0].id),
            Some(s.tickets[0].updated_at)
        );
        assert_eq!(
            activity(&s, &s.pull_requests[0].id),
            Some(s.pull_requests[0].updated_at)
        );
        assert_eq!(activity(&s, &s.checks[0].id), Some(s.checks[0].updated_at));
        assert_eq!(activity(&s, &s.groupings[0].id), None, "sin fecha");
        assert_eq!(activity(&s, &s.alerts[0].id), None, "sin fecha");
        assert_eq!(activity(&s, &id("fuera#1")), None);
    }

    #[test]
    fn only_tabs_with_an_activity_date_archive() {
        assert!(archives(Tab::Tickets));
        assert!(archives(Tab::PullRequests));
        assert!(archives(Tab::Checks));
        assert!(!archives(Tab::Groupings));
        assert!(!archives(Tab::Security));
    }

    // --- Estado ---

    fn full() -> Arrangement {
        let jira = ItemRef::new(ServiceId::new("jira"), "10011");
        Arrangement {
            orders: vec![
                (Tab::Tickets, vec![jira.clone(), id("a#1")]),
                (Tab::PullRequests, ids(&["a#2"])),
                (Tab::Groupings, ids(&["a/milestone/1"])),
                (Tab::Checks, ids(&["a/run/1"])),
                (Tab::Security, ids(&["a/dependabot/1"])),
            ],
            archived: vec![(jira, at(1_000)), (id("a#2"), at(2_000))],
            seen: ids(&["a/dependabot/1", "a/code-scanning/2"]),
            held: None,
        }
    }

    #[test]
    fn the_state_round_trips() {
        let mut state = store::State::default();
        full().write(&mut state);

        assert_eq!(state.order.tickets[0].service, "jira");
        assert_eq!(state.order.tickets[0].id, "10011");
        assert_eq!(state.archived[1].at, 2_000);
        assert_eq!(Arrangement::from_state(state), full());
    }

    #[test]
    fn an_empty_arrangement_writes_an_empty_state() {
        let mut state = store::State::default();
        full().write(&mut state);

        Arrangement::default().write(&mut state);

        assert_eq!(state, store::State::default());
    }

    #[test]
    fn a_repeated_id_in_the_state_counts_once() {
        let item = |id: &str| store::Item {
            service: "github".to_owned(),
            id: id.to_owned(),
        };
        let state = store::State {
            order: store::Order {
                tickets: vec![item("a"), item("b"), item("a")],
                ..store::Order::default()
            },
            archived: vec![
                store::Archived {
                    item: item("a"),
                    at: 1,
                },
                store::Archived {
                    item: item("a"),
                    at: 5,
                },
            ],
            seen_alerts: vec![item("x"), item("y"), item("x")],
        };

        let arrangement = Arrangement::from_state(state);

        assert_eq!(
            names(&arrangement.order(Tab::Tickets, &ids(&["a", "b"]))),
            ["a", "b"]
        );
        assert_eq!(arrangement.orders[0].1.len(), 2);
        assert_eq!(arrangement.archived, vec![(id("a"), at(1))]);
        assert_eq!(names(arrangement.seen()), ["x", "y"]);
    }

    #[test]
    fn the_held_alert_is_not_written() {
        let mut arrangement = Arrangement::default();
        arrangement.choose(&id("a/dependabot/1"), true);
        let mut state = store::State::default();

        arrangement.write(&mut state);
        let back = Arrangement::from_state(state);

        assert_eq!(back.seen(), arrangement.seen());
        assert!(!back.holds(&id("a/dependabot/1")), "es de la sesión");
    }

    // --- Alertas vistas (#74) ---

    #[test]
    fn choosing_an_alert_marks_it_seen_once_and_holds_it() {
        let mut arrangement = Arrangement::default();
        let alert = id("a/dependabot/1");

        assert!(arrangement.choose(&alert, true));
        assert_eq!(arrangement.seen(), std::slice::from_ref(&alert));
        assert!(arrangement.holds(&alert));

        // Elegirla de nuevo (Enter, o un clic sobre ella) no cambia nada.
        assert!(!arrangement.choose(&alert, true));
        assert_eq!(arrangement.seen(), std::slice::from_ref(&alert));
        assert!(arrangement.holds(&alert), "sigue retenida");
    }

    #[test]
    fn choosing_another_row_releases_the_held_alert() {
        let mut arrangement = Arrangement::default();
        let (first, second) = (id("a/dependabot/1"), id("a/dependabot/2"));
        arrangement.choose(&first, true);

        assert!(arrangement.choose(&second, true));
        assert!(!arrangement.holds(&first));
        assert!(arrangement.holds(&second));

        // Una fila de otra pestaña también la suelta, sin marcar nada.
        assert!(!arrangement.choose(&id("a#1"), false));
        assert!(!arrangement.holds(&second));
        assert_eq!(arrangement.seen(), [first.clone(), second]);

        // Una ya vista no se retiene: no vuelve a "Te necesita".
        assert!(!arrangement.choose(&first, true));
        assert!(!arrangement.holds(&first));
    }

    #[test]
    fn choosing_a_row_that_is_not_an_alert_marks_nothing() {
        let mut arrangement = Arrangement::default();

        assert!(!arrangement.choose(&id("a#1"), false));

        assert!(arrangement.seen().is_empty());
        assert!(!arrangement.holds(&id("a#1")));
    }

    #[test]
    fn prune_removes_seen_alerts_that_are_not_in_the_data() {
        let s = demo::snapshot();
        let alert = s.alerts[0].id.clone();
        let mut arrangement = Arrangement::default();
        arrangement.choose(&alert, true);
        arrangement.choose(&id("fuera/dependabot/9"), true);

        assert!(arrangement.prune(&s));

        assert_eq!(arrangement.seen(), [alert]);
        assert!(!arrangement.prune(&s), "la segunda vez no hay nada");
    }

    // --- Guardar ---

    fn fresh(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp/app-arrange")
            .join(name);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn saving_writes_the_pruned_change_and_load_reads_it() {
        let dir = fresh("save_load");
        let (s, ticket, ticket_at, _, _) = demo_pieces();
        let mut arrangement = saved(&["fuera#1", &ticket.id]);
        arrangement.archive(&ticket, demo::now(), ticket_at);
        let mut file = StateFile::file(dir.join(store::STATE_FILE));

        assert_eq!(
            file.save_order(Tab::Tickets, &arrangement, &s),
            Saved::Written
        );
        assert_eq!(file.save_mark(&ticket, &arrangement, &s), Saved::Written);
        assert_eq!(file.save_mark(&ticket, &arrangement, &s), Saved::Unchanged);

        // "fuera#1" no está en los datos: la poda lo saca del archivo.
        let mut pruned = arrangement.clone();
        pruned.prune(&s);
        assert_eq!(load(&dir), pruned);
        assert_eq!(pruned.orders, vec![(Tab::Tickets, vec![ticket])]);
        assert_eq!(file.notice(), None);
    }

    #[test]
    fn in_memory_nothing_is_written() {
        let dir = fresh("memory");
        let (s, ticket, ticket_at, _, _) = demo_pieces();
        let mut arrangement = Arrangement::default();
        arrangement.archive(&ticket, demo::now(), ticket_at);
        let mut file = StateFile::memory();

        assert_eq!(file.save_mark(&ticket, &arrangement, &s), Saved::InMemory);

        assert!(!file.saves());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    }

    #[test]
    fn a_failed_save_keeps_the_change_and_says_so_until_one_works() {
        let dir = fresh("failed");
        // Una carpeta donde va el archivo: el rename falla.
        let path = dir.join(store::STATE_FILE);
        std::fs::create_dir(&path).unwrap();
        let (s, ticket, ticket_at, _, _) = demo_pieces();
        let mut arrangement = Arrangement::default();
        arrangement.archive(&ticket, demo::now(), ticket_at);
        let mut file = StateFile::file(path.clone());

        assert_eq!(file.save_mark(&ticket, &arrangement, &s), Saved::Failed);
        assert_eq!(file.notice(), Some(SAVE_FAILED));
        assert_eq!(arrangement.archived_at(&ticket), Some(demo::now()));

        // El próximo guardado, de otra parte, escribe también lo que falló.
        std::fs::remove_dir(&path).unwrap();
        let prs = pull_requests(&s);
        assert!(arrangement.shift(Tab::PullRequests, &prs, &prs, &prs[1], Shift::Up));
        assert_eq!(
            file.save_order(Tab::PullRequests, &arrangement, &s),
            Saved::Written
        );
        assert_eq!(file.notice(), None);
        assert_eq!(load(&dir), arrangement);
    }

    /// Los PRs del demo, en el orden del snapshot.
    fn pull_requests(s: &Snapshot) -> Vec<ItemRef> {
        s.pull_requests.iter().map(|p| p.id.clone()).collect()
    }

    #[test]
    fn two_instances_on_the_same_file_do_not_undo_each_other() {
        let dir = fresh("two_instances");
        let path = dir.join(store::STATE_FILE);
        let (s, ticket, ticket_at, _, _) = demo_pieces();
        let prs = pull_requests(&s);
        // Las dos abren con el archivo vacío.
        let (mut a, mut file_a) = (Arrangement::default(), StateFile::file(path.clone()));
        let (mut b, mut file_b) = (Arrangement::default(), StateFile::file(path.clone()));

        // A archiva el ticket; después B, que no lo sabe, mueve un PR.
        a.archive(&ticket, demo::now(), ticket_at);
        assert_eq!(file_a.save_mark(&ticket, &a, &s), Saved::Written);
        assert!(b.shift(Tab::PullRequests, &prs, &prs, &prs[1], Shift::Up));
        assert_eq!(file_b.save_order(Tab::PullRequests, &b, &s), Saved::Written);

        let both = load(&dir);
        assert_eq!(
            both.archived_at(&ticket),
            Some(demo::now()),
            "B no lo desarchiva"
        );
        assert_eq!(
            both.order(Tab::PullRequests, &prs),
            b.order(Tab::PullRequests, &prs)
        );

        // A desarchiva: el orden de B se queda.
        a.unarchive(&ticket);
        assert_eq!(file_a.save_mark(&ticket, &a, &s), Saved::Written);
        let after = load(&dir);
        assert_eq!(after.archived_at(&ticket), None);
        assert_eq!(
            after.order(Tab::PullRequests, &prs),
            b.order(Tab::PullRequests, &prs)
        );
    }

    #[test]
    fn saving_a_seen_alert_writes_it_once_and_load_reads_it() {
        let dir = fresh("seen");
        let s = demo::snapshot();
        let alert = s.alerts[0].id.clone();
        let mut arrangement = Arrangement::default();
        let mut file = StateFile::file(dir.join(store::STATE_FILE));

        arrangement.choose(&alert, true);
        assert_eq!(file.save_seen(&alert, &s), Saved::Written);
        assert_eq!(file.save_seen(&alert, &s), Saved::Unchanged);

        assert_eq!(load(&dir).seen(), [alert]);
    }

    #[test]
    fn a_seen_alert_in_memory_writes_nothing() {
        let dir = fresh("seen_memory");
        let s = demo::snapshot();
        let mut file = StateFile::memory();

        assert_eq!(file.save_seen(&s.alerts[0].id, &s), Saved::InMemory);

        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    }

    #[test]
    fn two_instances_keep_the_alerts_each_one_saw() {
        let dir = fresh("seen_two_instances");
        let path = dir.join(store::STATE_FILE);
        let s = demo::snapshot();
        let (first, second) = (s.alerts[0].id.clone(), s.alerts[2].id.clone());
        let (mut file_a, mut file_b) = (StateFile::file(path.clone()), StateFile::file(path));

        assert_eq!(file_a.save_seen(&first, &s), Saved::Written);
        assert_eq!(file_b.save_seen(&second, &s), Saved::Written);

        assert_eq!(load(&dir).seen(), [first, second]);
    }

    #[test]
    fn saving_prunes_seen_alerts_that_are_gone() {
        let dir = fresh("seen_prune");
        let path = dir.join(store::STATE_FILE);
        let s = demo::snapshot();
        let gone = id("fuera/dependabot/9");
        let mut file = StateFile::file(path.clone());
        // Otra instancia, con otros datos, la guardó antes.
        let mut state = store::State::default();
        Arrangement {
            seen: vec![gone],
            ..Arrangement::default()
        }
        .write(&mut state);
        store::save_state(&path, &state).unwrap();

        assert_eq!(file.save_seen(&s.alerts[0].id, &s), Saved::Written);

        assert_eq!(load(&dir).seen(), [s.alerts[0].id.clone()]);
    }

    #[test]
    fn load_without_a_file_or_with_a_broken_one_is_empty() {
        let dir = fresh("load_empty");
        assert_eq!(load(&dir), Arrangement::default());

        std::fs::write(dir.join(store::STATE_FILE), "no es json").unwrap();
        assert_eq!(load(&dir), Arrangement::default());
    }
}

//! Abrir una pieza en el navegador del sistema (#65). El lanzador real vive
//! en `ui`, detrás de `Opener`; aquí se decide si se lanza y qué aviso queda.
//!
//! Solo llega aquí una `WebUrl`, que ya pasó la validación de `domain`.

use std::fmt::Debug;

use domain::{ItemRef, WebUrl};

use crate::detail::{Detail, Link};

/// El aviso de `--demo`: el botón no lanza nada (decisión de la IA).
pub const DEMO_NOTICE: &str = "Demo: no se abre el navegador.";

/// El aviso si el lanzador falla. No lleva la URL.
pub const FAILED_NOTICE: &str = "No se pudo abrir el navegador.";

/// Lanza el navegador del sistema con una URL.
pub trait Opener: Debug {
    /// Lanza sin esperar a que el navegador termine.
    fn open(&self, url: &WebUrl) -> Result<(), OpenFailed>;
}

/// El lanzador no pudo lanzar el navegador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenFailed;

/// El botón "Abrir en …" y el aviso que deja.
#[derive(Debug)]
pub struct Browser {
    opener: Box<dyn Opener>,
    demo: bool,
    /// La pieza en que se apretó el botón y su aviso.
    notice: Option<(ItemRef, &'static str)>,
}

impl Browser {
    /// Con `demo`, nunca llama a `opener`.
    pub fn new(opener: Box<dyn Opener>, demo: bool) -> Self {
        Self {
            opener,
            demo,
            notice: None,
        }
    }

    /// El botón del detalle: abre la pieza elegida `chosen` con el link de
    /// su `detail`. Sin pieza elegida, sin detalle o sin link, no hace nada.
    pub fn open_chosen(&mut self, chosen: Option<&ItemRef>, detail: Option<&Detail>) {
        if let (Some(id), Some(link)) = (chosen, detail.and_then(|d| d.link.as_ref())) {
            self.open(id, link);
        }
    }

    /// Abre `link`, de la pieza `id`.
    fn open(&mut self, id: &ItemRef, link: &Link) {
        let notice = if self.demo {
            Some(DEMO_NOTICE)
        } else {
            self.opener.open(&link.url).err().map(|_| FAILED_NOTICE)
        };
        self.notice = notice.map(|text| (id.clone(), text));
    }

    /// El aviso de la pieza elegida, si se apretó su botón y dejó uno.
    pub fn notice(&self, chosen: Option<&ItemRef>) -> Option<&'static str> {
        let (id, text) = self.notice.as_ref()?;
        (Some(id) == chosen).then_some(*text)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use domain::{ServiceId, WebHosts};

    use super::*;
    use crate::tabs::Tab;
    use crate::{Filter, demo};

    /// Lanzador falso: anota cada URL y responde lo que se le pida.
    #[derive(Debug, Clone, Default)]
    struct FakeOpener {
        calls: Rc<RefCell<Vec<String>>>,
        fails: bool,
    }

    impl Opener for FakeOpener {
        fn open(&self, url: &WebUrl) -> Result<(), OpenFailed> {
            self.calls.borrow_mut().push(url.as_str().to_owned());
            if self.fails { Err(OpenFailed) } else { Ok(()) }
        }
    }

    fn github(id: &str) -> ItemRef {
        ItemRef::new(ServiceId::new("github"), id)
    }

    fn link(raw: &str) -> Link {
        let hosts = WebHosts::default().with(ServiceId::new("github"), "github.example");
        Link {
            label: "Abrir en GitHub".to_owned(),
            url: hosts
                .url(&ServiceId::new("github"), raw)
                .expect("URL válida"),
        }
    }

    const URL: &str = "https://github.example/demo/bandeja/issues/16?x=%2F#c-1";

    #[test]
    fn opener_gets_the_exact_url_and_no_notice_is_left() {
        let fake = FakeOpener::default();
        let mut browser = Browser::new(Box::new(fake.clone()), false);
        let modo = github("demo/bandeja#16");

        browser.open(&modo, &link(URL));

        assert_eq!(*fake.calls.borrow(), vec![URL.to_owned()]);
        assert_eq!(browser.notice(Some(&modo)), None);
    }

    #[test]
    fn demo_never_calls_the_opener_and_says_so() {
        let fake = FakeOpener::default();
        let mut browser = Browser::new(Box::new(fake.clone()), true);
        let modo = github("demo/bandeja#16");

        browser.open(&modo, &link(URL));
        browser.open(&modo, &link(URL));

        assert!(fake.calls.borrow().is_empty());
        assert_eq!(browser.notice(Some(&modo)), Some(DEMO_NOTICE));
    }

    #[test]
    fn failed_open_leaves_a_short_notice_without_the_url() {
        let fake = FakeOpener {
            fails: true,
            ..FakeOpener::default()
        };
        let mut browser = Browser::new(Box::new(fake.clone()), false);
        let modo = github("demo/bandeja#16");

        browser.open(&modo, &link(URL));

        assert_eq!(fake.calls.borrow().len(), 1);
        assert_eq!(browser.notice(Some(&modo)), Some(FAILED_NOTICE));
        assert!(!FAILED_NOTICE.contains("github.example"));
    }

    #[test]
    fn notice_belongs_to_the_piece_where_the_button_was_pressed() {
        let mut browser = Browser::new(Box::new(FakeOpener::default()), true);
        let modo = github("demo/bandeja#16");
        let otro = github("demo/bandeja#17");

        assert_eq!(browser.notice(Some(&modo)), None);
        browser.open(&modo, &link(URL));

        assert_eq!(browser.notice(Some(&otro)), None);
        assert_eq!(browser.notice(None), None);
        assert_eq!(browser.notice(Some(&modo)), Some(DEMO_NOTICE));
    }

    #[test]
    fn a_successful_open_clears_an_old_notice() {
        let fake = FakeOpener {
            fails: true,
            ..FakeOpener::default()
        };
        let mut browser = Browser::new(Box::new(fake.clone()), false);
        let modo = github("demo/bandeja#16");
        browser.open(&modo, &link(URL));
        assert_eq!(browser.notice(Some(&modo)), Some(FAILED_NOTICE));

        let mut browser = Browser {
            opener: Box::new(FakeOpener::default()),
            ..browser
        };
        browser.open(&modo, &link(URL));

        assert_eq!(browser.notice(Some(&modo)), None);
    }

    // --- El botón del detalle ---

    fn demo_detail(id: &ItemRef) -> Option<Detail> {
        Detail::of(
            Tab::Tickets,
            id,
            &demo::snapshot(),
            &demo::context(),
            &Filter::All,
        )
    }

    #[test]
    fn chosen_piece_opens_the_url_of_its_detail() {
        let fake = FakeOpener::default();
        let mut browser = Browser::new(Box::new(fake.clone()), false);
        let modo = github("demo/bandeja#16");

        browser.open_chosen(Some(&modo), demo_detail(&modo).as_ref());

        assert_eq!(
            *fake.calls.borrow(),
            vec!["https://github.example/demo/bandeja/issues/16".to_owned()]
        );
    }

    #[test]
    fn chosen_piece_in_demo_leaves_the_notice_without_opening() {
        let fake = FakeOpener::default();
        let mut browser = Browser::new(Box::new(fake.clone()), true);
        let modo = github("demo/bandeja#16");

        browser.open_chosen(Some(&modo), demo_detail(&modo).as_ref());

        assert!(fake.calls.borrow().is_empty());
        assert_eq!(browser.notice(Some(&modo)), Some(DEMO_NOTICE));
    }

    #[test]
    fn nothing_chosen_no_detail_or_no_link_opens_nothing() {
        let fake = FakeOpener::default();
        let mut browser = Browser::new(Box::new(fake.clone()), false);
        let modo = github("demo/bandeja#16");
        let detail = demo_detail(&modo);
        let mut without_link = detail.clone();
        if let Some(d) = without_link.as_mut() {
            d.link = None;
        }

        browser.open_chosen(None, detail.as_ref());
        browser.open_chosen(Some(&modo), None);
        browser.open_chosen(Some(&modo), without_link.as_ref());

        assert!(fake.calls.borrow().is_empty());
        assert_eq!(browser.notice(Some(&modo)), None);
    }
}

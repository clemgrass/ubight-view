//! Bandeja mínima en Slint para la prueba de RAM (0001): panel redimensionable,
//! carpeta plegable y barra de bloques. Slint no trae paneles arrastrables:
//! el borde es un TouchArea propio.

slint::slint! {
    #[edition = "1.19"]
    export component Tray inherits Window {
        title: "bandeja-slint";
        preferred-width: 900px;
        preferred-height: 600px;
        background: #1b1b1b;

        property <length> panel-width: 240px;
        property <bool> folder-open: true;
        property <int> blocks: 10;
        property <int> done: 6;

        Rectangle {
            x: 0; y: 0;
            width: root.panel-width;
            height: root.height;
            background: #232323;

            VerticalLayout {
                alignment: start;
                padding: 8px;
                spacing: 4px;
                TouchArea {
                    height: 20px;
                    clicked => { root.folder-open = !root.folder-open; }
                    Text { x: 0; text: (root.folder-open ? "▼ " : "▶ ") + "Carpeta"; color: #e0e0e0; }
                }
                if root.folder-open : VerticalLayout {
                    padding-left: 16px;
                    spacing: 4px;
                    for name in ["repo-uno", "repo-dos", "repo-tres"] : Text { text: name; color: #c0c0c0; }
                }
            }
        }

        // Borde arrastrable del panel.
        TouchArea {
            x: root.panel-width - 3px; y: 0;
            width: 6px;
            height: root.height;
            mouse-cursor: col-resize;
            moved => {
                root.panel-width = max(120px, min(root.width - 120px, root.panel-width + self.mouse-x - self.pressed-x));
            }
        }

        VerticalLayout {
            x: root.panel-width + 12px; y: 0;
            width: root.width - root.panel-width - 24px;
            alignment: start;
            padding-top: 8px;
            spacing: 8px;
            Text { text: "Milestone de prueba"; font-size: 18px; color: #e0e0e0; }
            HorizontalLayout {
                alignment: start;
                spacing: 4px;
                for i in root.blocks : Rectangle {
                    width: 24px;
                    height: 16px;
                    border-radius: 2px;
                    background: i < root.done ? #3fb950 : #30363d;
                }
            }
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    Tray::new()?.run()
}

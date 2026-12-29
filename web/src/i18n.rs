//! UI translations in six languages (DE, EN, ES, FR, IT, NL).
//!
//! Language is picked from `localStorage` (`filagram_lang`), falling back to the browser
//! language and finally English.

use std::cell::Cell;

use js_sys::Reflect;
use wasm_bindgen::prelude::*;

use crate::{el, set_text, storage_get, storage_set};

const LANG_KEY: &str = "filagram_lang";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    De = 0,
    En = 1,
    Es = 2,
    Fr = 3,
    It = 4,
    Nl = 5,
}

impl Lang {
    pub fn from_code(code: &str) -> Option<Self> {
        let primary = code.trim().split(['-', '_']).next().unwrap_or("");
        if primary.eq_ignore_ascii_case("de") {
            Some(Self::De)
        } else if primary.eq_ignore_ascii_case("en") {
            Some(Self::En)
        } else if primary.eq_ignore_ascii_case("es") {
            Some(Self::Es)
        } else if primary.eq_ignore_ascii_case("fr") {
            Some(Self::Fr)
        } else if primary.eq_ignore_ascii_case("it") {
            Some(Self::It)
        } else if primary.eq_ignore_ascii_case("nl") {
            Some(Self::Nl)
        } else {
            None
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::De => "de",
            Self::En => "en",
            Self::Es => "es",
            Self::Fr => "fr",
            Self::It => "it",
            Self::Nl => "nl",
        }
    }
}

thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::En) };
}

#[cfg(test)]
pub fn set_lang(lang: Lang) {
    CURRENT.set(lang);
}

/// Picks a string for the active language from `[de, en, es, fr, it, nl]`.
pub fn pick(s: [&'static str; 6]) -> &'static str {
    s[CURRENT.get() as usize]
}

/// Formats a template containing `{0}` (and optionally `{1}`, `{2}`).
pub fn fmt1(s: [&'static str; 6], a: &str) -> String {
    pick(s).replace("{0}", a)
}

pub fn fmt2(s: [&'static str; 6], a: &str, b: &str) -> String {
    pick(s).replace("{0}", a).replace("{1}", b)
}

pub fn fmt3(s: [&'static str; 6], a: &str, b: &str, c: &str) -> String {
    pick(s).replace("{0}", a).replace("{1}", b).replace("{2}", c)
}

/// Detects the starting language, applies static labels and wires the header switcher.
pub fn init(on_change: impl Fn() + 'static) {
    let saved = storage_get(LANG_KEY).and_then(|c| Lang::from_code(&c));
    let detected = browser_lang();
    CURRENT.set(saved.or(detected).unwrap_or(Lang::En));
    apply_dom();

    let cb = Closure::<dyn FnMut()>::new(move || {
        let code = crate::form::value("lang");
        if let Some(lang) = Lang::from_code(&code) {
            CURRENT.set(lang);
            storage_set(LANG_KEY, lang.code());
            apply_dom();
            on_change();
        }
    });
    el("lang").set_onchange(Some(cb.as_ref().unchecked_ref()));
    cb.forget();
}

fn browser_lang() -> Option<Lang> {
    let window = web_sys::window()?;
    let nav = Reflect::get(&window, &"navigator".into()).ok()?;
    let lang = Reflect::get(&nav, &"language".into()).ok()?.as_string()?;
    Lang::from_code(&lang)
}

pub fn apply_dom() {
    let lang = CURRENT.get();
    if let Some(doc) = web_sys::window().and_then(|w| w.document())
        && let Some(root) = doc.document_element()
    {
        let _ = root.set_attribute("lang", lang.code());
    }
    crate::form::set_value("lang", lang.code());

    let texts: [(&str, [&str; 6]); 39] = [
        (
            "i_gross",
            [
                "Waage (Brutto)",
                "Scale (gross)",
                "Báscula (bruto)",
                "Balance (brut)",
                "Bilancia (lordo)",
                "Weegschaal (bruto)",
            ],
        ),
        (
            "i_empty_hint",
            [
                "Leerer Teller = 0 g",
                "Empty plate = 0 g",
                "Plato vacío = 0 g",
                "Plateau vide = 0 g",
                "Piatto vuoto = 0 g",
                "Leeg plateau = 0 g",
            ],
        ),
        ("tare", ["Nullpunkt setzen", "Set zero", "Poner a cero", "Tarer", "Azzera", "Nulpunt zetten"]),
        (
            "i_net",
            [
                "Filament (Netto)",
                "Filament (net)",
                "Filamento (neto)",
                "Filament (net)",
                "Filamento (netto)",
                "Filament (netto)",
            ],
        ),
        (
            "i_fastwrite",
            [
                "ohne Nachfrage",
                "skip confirm",
                "sin confirmar",
                "sans confirmer",
                "senza conferma",
                "zonder bevestiging",
            ],
        ),
        ("gotag", WRITE_TAG),
        (
            "i_detected",
            [
                "Erkannte Spule",
                "Detected spool",
                "Bobina detectada",
                "Bobine détectée",
                "Bobina rilevata",
                "Herkende spoel",
            ],
        ),
        ("tagsummary", WRITE_TAG),
        ("i_sec_tpl", ["Vorlage", "Template", "Plantilla", "Modèle", "Modello", "Sjabloon"]),
        ("i_lbl_tpl", ["Gespeichert", "Saved", "Guardada", "Enregistré", "Salvato", "Opgeslagen"]),
        ("f_tplsave", ["Merken", "Save", "Guardar", "Mémoriser", "Salva", "Opslaan"]),
        ("i_sec_mat", ["Material", "Material", "Material", "Matériau", "Materiale", "Materiaal"]),
        ("i_lbl_brand", ROW_BRAND),
        ("i_lbl_name", ROW_MATERIAL),
        ("i_lbl_type", ROW_TYPE),
        ("i_lbl_color", ROW_COLOR),
        ("i_sec_weights", ["Gewichte", "Weights", "Pesos", "Poids", "Pesi", "Gewichten"]),
        (
            "i_lbl_full",
            ["Füllgewicht (g)", "Net weight (g)", "Peso neto (g)", "Poids net (g)", "Peso netto (g)", "Vulgewicht (g)"],
        ),
        (
            "i_lbl_empty",
            [
                "Leerspule (g)",
                "Empty spool (g)",
                "Bobina vacía (g)",
                "Bobine vide (g)",
                "Bobina vuota (g)",
                "Lege spoel (g)",
            ],
        ),
        ("f_weigh", ["Wiegen", "Weigh", "Pesar", "Peser", "Pesa", "Wegen"]),
        ("f_usesuggest", APPLY_BTN),
        (
            "i_lbl_rest",
            [
                "Filament übrig (g)",
                "Filament left (g)",
                "Filamento restante (g)",
                "Filament restant (g)",
                "Filamento rimasto (g)",
                "Filament over (g)",
            ],
        ),
        (
            "f_fromscale",
            ["Von der Waage", "From scale", "De la báscula", "De la balance", "Dalla bilancia", "Van weegschaal"],
        ),
        (
            "i_sec_print",
            [
                "Druckparameter",
                "Print settings",
                "Parámetros de impresión",
                "Paramètres d’impression",
                "Parametri di stampa",
                "Printparameters",
            ],
        ),
        (
            "i_lbl_print",
            [
                "Drucktemperatur (°C)",
                "Print temp (°C)",
                "Temp. de impresión (°C)",
                "Temp. d’impression (°C)",
                "Temp. di stampa (°C)",
                "Printtemperatuur (°C)",
            ],
        ),
        (
            "i_lbl_bed",
            [
                "Betttemperatur (°C)",
                "Bed temp (°C)",
                "Temp. de cama (°C)",
                "Temp. du plateau (°C)",
                "Temp. del piatto (°C)",
                "Bedtemperatuur (°C)",
            ],
        ),
        (
            "i_lbl_density",
            [
                "Dichte (g/cm³)",
                "Density (g/cm³)",
                "Densidad (g/cm³)",
                "Densité (g/cm³)",
                "Densità (g/cm³)",
                "Dichtheid (g/cm³)",
            ],
        ),
        (
            "i_lbl_diam",
            ["Durchmesser (mm)", "Diameter (mm)", "Diámetro (mm)", "Diamètre (mm)", "Diametro (mm)", "Diameter (mm)"],
        ),
        ("f_clear", ["Leeren", "Clear", "Limpiar", "Effacer", "Svuota", "Wissen"]),
        ("f_fromtag", ["Vom Tag", "From tag", "Del tag", "Du tag", "Dal tag", "Van tag"]),
        (
            "f_write",
            [
                "Auf Tag schreiben",
                "Write to tag",
                "Grabar en etiqueta",
                "Écrire sur le tag",
                "Scrivi sul tag",
                "Op tag schrijven",
            ],
        ),
        ("i_settings", ["Einstellungen", "Settings", "Ajustes", "Paramètres", "Impostazioni", "Instellingen"]),
        ("i_sec_station", ["Station", "Station", "Estación", "Station", "Stazione", "Station"]),
        ("i_lbl_wifi", ["WLAN", "Wi-Fi", "Wi-Fi", "Wi-Fi", "Wi-Fi", "Wifi"]),
        ("i_lbl_ip", ["IP-Adresse", "IP address", "Dirección IP", "Adresse IP", "Indirizzo IP", "IP-adres"]),
        ("i_lbl_uptime", ["Läuft seit", "Uptime", "Activa desde hace", "Active depuis", "Attiva da", "Actief sinds"]),
        (
            "i_sm_fold",
            [
                "Spoolman (optional)",
                "Spoolman (optional)",
                "Spoolman (opcional)",
                "Spoolman (optionnel)",
                "Spoolman (opzionale)",
                "Spoolman (optioneel)",
            ],
        ),
        ("i_lbl_sm_url", ["Adresse", "Address", "Dirección", "Adresse", "Indirizzo", "Adres"]),
        ("s_save", ["Speichern", "Save", "Guardar", "Enregistrer", "Salva", "Opslaan"]),
    ];
    for (id, arr) in texts {
        set_text(id, pick(arr));
    }

    let more_texts: [(&str, [&str; 6]); 10] = [
        (
            "i_sm_url_hint",
            [
                "HTTP oder HTTPS (TLS 1.3), IP oder Hostname (auch mit Pfad). Leer lassen zum Abschalten.",
                "HTTP or HTTPS (TLS 1.3), IP or hostname (path optional). Leave empty to disable.",
                "HTTP o HTTPS (TLS 1.3), IP o nombre de host (con ruta opcional). Dejar vacío para desactivar.",
                "HTTP ou HTTPS (TLS 1.3), IP ou nom d’hôte (chemin optionnel). Laisser vide pour désactiver.",
                "HTTP o HTTPS (TLS 1.3), IP o hostname (percorso opzionale). Lascia vuoto per disattivare.",
                "HTTP of HTTPS (TLS 1.3), IP of hostnaam (pad optioneel). Laat leeg om uit te schakelen.",
            ],
        ),
        (
            "i_sec_cal",
            [
                "Waagen-Kalibrierung",
                "Scale calibration",
                "Calibración de báscula",
                "Calibration de la balance",
                "Calibrazione bilancia",
                "Weegschaalkalibratie",
            ],
        ),
        ("i_lbl_factor", ["Faktor", "Factor", "Factor", "Facteur", "Fattore", "Factor"]),
        ("s_cal_reset", ["Zurücksetzen", "Reset", "Restablecer", "Réinitialiser", "Ripristina", "Resetten"]),
        (
            "i_lbl_ref",
            [
                "Referenzgewicht (g)",
                "Reference weight (g)",
                "Peso de referencia (g)",
                "Poids de référence (g)",
                "Peso di riferimento (g)",
                "Referentiegewicht (g)",
            ],
        ),
        ("s_calibrate", ["Kalibrieren", "Calibrate", "Calibrar", "Calibrer", "Calibra", "Kalibreren"]),
        (
            "i_cal_hint",
            [
                "Erst leeren Teller tarieren, dann bekanntes Gewicht (50–5000 g) ruhig auflegen und „Kalibrieren“ klicken.",
                "Tare the empty plate first, then place a known weight (50–5000 g) steadily on it and click “Calibrate”.",
                "Primero tara el plato vacío, luego coloca un peso conocido (50–5000 g) sin moverlo y pulsa «Calibrar».",
                "Tarez d’abord le plateau vide, puis posez un poids connu (50–5000 g) bien stable et cliquez sur « Calibrer ».",
                "Prima azzera il piatto vuoto, poi posa un peso noto (50–5000 g) fermo sul piatto e clicca su «Calibra».",
                "Zet eerst het nulpunt met leeg plateau, leg dan een bekend gewicht (50–5000 g) rustig neer en klik op ‘Kalibreren’.",
            ],
        ),
        (
            "i_sec_ota",
            [
                "Firmware-Update",
                "Firmware update",
                "Actualización de firmware",
                "Mise à jour du firmware",
                "Aggiornamento firmware",
                "Firmware-update",
            ],
        ),
        (
            "i_lbl_file",
            ["Manuelle Datei", "Manual file", "Archivo manual", "Fichier manuel", "File manuale", "Handmatig bestand"],
        ),
        ("u_upload", ["Aufspielen", "Upload", "Subir", "Téléverser", "Carica", "Uploaden"]),
    ];
    for (id, arr) in more_texts {
        set_text(id, pick(arr));
    }
    set_text("i_lbl_online", pick(["Online", "Online", "En línea", "En ligne", "Online", "Online"]));
    set_text(
        "u_check",
        pick([
            "Nach Update suchen",
            "Check for update",
            "Buscar actualización",
            "Vérifier les mises à jour",
            "Cerca aggiornamenti",
            "Zoek updates",
        ]),
    );
    set_text("u_install", pick(["Installieren", "Install", "Instalar", "Installer", "Installa", "Installeren"]));
    set_text(
        "i_lbl_confirm",
        pick(["Bestätigung", "Confirmation", "Confirmación", "Confirmation", "Conferma", "Bevestiging"]),
    );
    set_text(
        "i_source",
        pick([
            "Quellcode auf GitHub",
            "Source code on GitHub",
            "Código fuente en GitHub",
            "Code source sur GitHub",
            "Codice sorgente su GitHub",
            "Broncode op GitHub",
        ]),
    );

    // Hints containing inline <code> or <a>
    el("i_station_hint").set_inner_html(pick([
        "Erreichbar unter <code>http://filagram.local/</code>. WLAN wird bei Bedarf über USB (Installationsseite) geändert.",
        "Reachable at <code>http://filagram.local/</code>. Change Wi-Fi over USB using the install page if needed.",
        "Accesible en <code>http://filagram.local/</code>. Cambia el Wi-Fi por USB desde la página de instalación si es necesario.",
        "Accessible sur <code>http://filagram.local/</code>. Changez le Wi-Fi par USB via la page d’installation si besoin.",
        "Raggiungibile su <code>http://filagram.local/</code>. Se serve, cambia il Wi-Fi via USB dalla pagina di installazione.",
        "Bereikbaar via <code>http://filagram.local/</code>. Wijzig wifi indien nodig via USB op de installatiepagina.",
    ]));
    el("i_sm_hint").set_inner_html(pick([
        r#"Nur wenn du <a href="https://github.com/Donkie/Spoolman" target="_blank" rel="noopener">Spoolman</a> nutzt. Ohne Adresse arbeitet die Station allein, alle Daten stehen auf dem Tag."#,
        r#"Only if you run <a href="https://github.com/Donkie/Spoolman" target="_blank" rel="noopener">Spoolman</a>. Leave blank to run standalone—all data stays on the tag."#,
        r#"Solo si usas <a href="https://github.com/Donkie/Spoolman" target="_blank" rel="noopener">Spoolman</a>. Sin dirección la estación trabaja sola y los datos quedan en la etiqueta."#,
        r#"Uniquement si vous utilisez <a href="https://github.com/Donkie/Spoolman" target="_blank" rel="noopener">Spoolman</a>. Sans adresse, la station fonctionne seule et tout reste sur le tag."#,
        r#"Solo se usi <a href="https://github.com/Donkie/Spoolman" target="_blank" rel="noopener">Spoolman</a>. Senza indirizzo la stazione lavora da sola e i dati restano sul tag."#,
        r#"Alleen als je <a href="https://github.com/Donkie/Spoolman" target="_blank" rel="noopener">Spoolman</a> gebruikt. Zonder adres werkt het station zelfstandig en blijft alles op de tag."#,
    ]));
    el("i_online_hint").set_inner_html(pick([
        "Prüft nur auf Klick. Lädt direkt von <code>schnuecks.github.io/filagram</code>; Einstellungen, Nullpunkt und Kalibrierung bleiben erhalten.",
        "Only checks when you click. Downloads directly from <code>schnuecks.github.io/filagram</code>; settings, zero point and calibration are preserved.",
        "Solo comprueba al pulsar. Descarga directamente desde <code>schnuecks.github.io/filagram</code>; se conservan ajustes, cero y calibración.",
        "Vérifie uniquement sur clic. Télécharge directement depuis <code>schnuecks.github.io/filagram</code> ; réglages, zéro et calibration sont conservés.",
        "Controlla solo al clic. Scarica direttamente da <code>schnuecks.github.io/filagram</code>; impostazioni, zero e calibrazione restano salvati.",
        "Controleert alleen bij klikken. Downloadt direct vanaf <code>schnuecks.github.io/filagram</code>; instellingen, nulpunt en kalibratie blijven behouden.",
    ]));
    el("i_ota_hint").set_inner_html(pick([
        r#"Oder <code>filagram-app.bin</code> aus dem <a href="https://github.com/Schnuecks/filagram/releases/latest" target="_blank" rel="noopener">neuesten Release</a> manuell hochladen."#,
        r#"Or upload <code>filagram-app.bin</code> from the <a href="https://github.com/Schnuecks/filagram/releases/latest" target="_blank" rel="noopener">latest release</a> manually."#,
        r#"O sube manualmente <code>filagram-app.bin</code> de la <a href="https://github.com/Schnuecks/filagram/releases/latest" target="_blank" rel="noopener">última versión</a>."#,
        r#"Ou téléversez manuellement <code>filagram-app.bin</code> depuis la <a href="https://github.com/Schnuecks/filagram/releases/latest" target="_blank" rel="noopener">dernière version</a>."#,
        r#"Oppure carica manualmente <code>filagram-app.bin</code> dall’<a href="https://github.com/Schnuecks/filagram/releases/latest" target="_blank" rel="noopener">ultima versione</a>."#,
        r#"Of upload <code>filagram-app.bin</code> uit de <a href="https://github.com/Schnuecks/filagram/releases/latest" target="_blank" rel="noopener">nieuwste release</a> handmatig."#,
    ]));

    // Placeholders and titles
    let _ = el("f_pickq").set_attribute(
        "placeholder",
        pick(["Suchen …", "Search …", "Buscar …", "Rechercher …", "Cerca …", "Zoeken …"]),
    );
    let _ = el("f_pickq").set_attribute(
        "aria-label",
        pick([
            "Spule suchen",
            "Search spool",
            "Buscar bobina",
            "Rechercher une bobine",
            "Cerca bobina",
            "Spoel zoeken",
        ]),
    );
    let _ = el("f_spool")
        .set_attribute("placeholder", pick(["z. B. 44", "e.g. 44", "p. ej. 44", "ex. 44", "es. 44", "bijv. 44"]));
    let _ = el("f_name").set_attribute(
        "placeholder",
        pick([
            "z. B. PLA+ Light Brown",
            "e.g. PLA+ Light Brown",
            "p. ej. PLA+ Light Brown",
            "ex. PLA+ Light Brown",
            "es. PLA+ Light Brown",
            "bijv. PLA+ Light Brown",
        ]),
    );
    let _ = el("f_rest").set_attribute("placeholder", pick(["voll", "full", "llena", "pleine", "piena", "vol"]));
    let _ = el("f_tpldel").set_attribute(
        "title",
        pick([
            "Vorlage löschen",
            "Delete template",
            "Eliminar plantilla",
            "Supprimer le modèle",
            "Elimina modello",
            "Sjabloon verwijderen",
        ]),
    );
}

// ---------- Shared constants (order: [de, en, es, fr, it, nl])

pub const NO_CONNECTION: [&str; 6] = [
    "Keine Verbindung zur Station.",
    "No connection to the station.",
    "Sin conexión con la estación.",
    "Aucune connexion à la station.",
    "Nessuna connessione alla stazione.",
    "Geen verbinding met het station.",
];

pub const WRITE_TAG: [&str; 6] =
    ["Tag beschreiben", "Write tag", "Grabar etiqueta", "Écrire le tag", "Scrivi tag", "Tag schrijven"];

pub const APPLY_BTN: [&str; 6] = ["Übernehmen", "Apply", "Aplicar", "Appliquer", "Applica", "Overnemen"];

pub const LINK_BTN: [&str; 6] = ["Verknüpfen", "Link", "Vincular", "Lier", "Collega", "Koppelen"];

pub const SAVE_WEIGHT: [&str; 6] =
    ["Gewicht speichern", "Save weight", "Guardar peso", "Enregistrer le poids", "Salva peso", "Gewicht opslaan"];

pub const SEND_SPOOLMAN: [&str; 6] = [
    "An Spoolman senden",
    "Send to Spoolman",
    "Enviar a Spoolman",
    "Envoyer à Spoolman",
    "Invia a Spoolman",
    "Naar Spoolman sturen",
];

// Spread / scale stability
pub const SPREAD_STEADY: [&str; 6] = [
    "ruhig (Streuung {0} g)",
    "steady (spread {0} g)",
    "estable (variación {0} g)",
    "stable (écart {0} g)",
    "stabile (variazione {0} g)",
    "stabiel (spreiding {0} g)",
];

pub const SPREAD_SETTLING: [&str; 6] = [
    "wird ruhig … (Streuung {0} g)",
    "settling … (spread {0} g)",
    "estabilizando … (variación {0} g)",
    "stabilisation … (écart {0} g)",
    "stabilizzazione … (variazione {0} g)",
    "stabiliseert … (spreiding {0} g)",
];

pub const SPREAD_MOVING: [&str; 6] = [
    "schwingt … (Streuung {0} g)",
    "moving … (spread {0} g)",
    "oscilando … (variación {0} g)",
    "en mouvement … (écart {0} g)",
    "oscilla … (variazione {0} g)",
    "beweegt … (spreiding {0} g)",
];

// Detected spool table
pub const ROW_TAG: [&str; 6] = ["Tag", "Tag", "Etiqueta", "Tag", "Tag", "Tag"];
pub const NO_TAG_VAL: [&str; 6] = ["kein Tag", "no tag", "sin etiqueta", "aucun tag", "nessun tag", "geen tag"];
pub const ROW_BRAND: [&str; 6] = ["Hersteller", "Brand", "Fabricante", "Fabricant", "Produttore", "Fabrikant"];
pub const ROW_MATERIAL: [&str; 6] = ["Material", "Material", "Material", "Matériau", "Materiale", "Materiaal"];
pub const ROW_TYPE: [&str; 6] = ["Typ", "Type", "Tipo", "Type", "Tipo", "Type"];
pub const ROW_COLOR: [&str; 6] = ["Farbe", "Colour", "Color", "Couleur", "Colore", "Kleur"];
pub const ROW_EMPTY: [&str; 6] =
    ["Leerspule", "Empty spool", "Bobina vacía", "Bobine vide", "Bobina vuota", "Lege spoel"];
pub const ROW_FULL: [&str; 6] = ["Voll", "Full", "Llena", "Pleine", "Piena", "Vol"];
pub const ROW_TAG_REM: [&str; 6] = [
    "Laut Tag übrig",
    "Remaining on tag",
    "Restante en etiqueta",
    "Restant sur le tag",
    "Rimasto sul tag",
    "Volgens tag over",
];
pub const SRC_TAG: [&str; 6] = ["vom Tag", "from tag", "de la etiqueta", "du tag", "dal tag", "van tag"];
pub const SRC_TABLE: [&str; 6] = [
    "aus Leerspulen-Tabelle",
    "from empty-spool table",
    "de tabla de bobinas vacías",
    "de la table des bobines vides",
    "dalla tabella bobine vuote",
    "uit legespoelentabel",
];
pub const UNKNOWN: [&str; 6] = ["unbekannt", "unknown", "desconocido", "inconnu", "sconosciuto", "onbekend"];
pub const RANGE_FMT: [&str; 6] = [
    ", Spanne {0}–{1} g",
    ", range {0}–{1} g",
    ", rango {0}–{1} g",
    ", plage {0}–{1} g",
    ", intervallo {0}–{1} g",
    ", bereik {0}–{1} g",
];
pub const EMPTY_SM_STALE: [&str; 6] = [
    "Leerspule {0} g aus Spoolman · Tag sagt {1} g",
    "Empty spool {0} g from Spoolman · tag says {1} g",
    "Bobina vacía {0} g en Spoolman · etiqueta dice {1} g",
    "Bobine vide {0} g dans Spoolman · tag dit {1} g",
    "Bobina vuota {0} g da Spoolman · il tag dice {1} g",
    "Lege spoel {0} g uit Spoolman · tag zegt {1} g",
];
pub const EMPTY_SM: [&str; 6] = [
    "Leerspule {0} g aus Spoolman",
    "Empty spool {0} g from Spoolman",
    "Bobina vacía {0} g de Spoolman",
    "Bobine vide {0} g depuis Spoolman",
    "Bobina vuota {0} g da Spoolman",
    "Lege spoel {0} g uit Spoolman",
];

// Delta badge & filament note
pub const BADGE_STALE: [&str; 6] =
    ["Tag veraltet", "Tag outdated", "Etiqueta desactualizada", "Tag obsolète", "Tag obsoleto", "Tag verouderd"];
pub const BADGE_OK: [&str; 6] =
    ["Tag aktuell ✓", "Tag up to date ✓", "Etiqueta al día ✓", "Tag à jour ✓", "Tag aggiornato ✓", "Tag actueel ✓"];
pub const BADGE_MINUS: [&str; 6] = [
    "−{0} g seit Tag-Stand",
    "−{0} g since tag",
    "−{0} g desde etiqueta",
    "−{0} g depuis le tag",
    "−{0} g dal tag",
    "−{0} g t.o.v. tag",
];
pub const BADGE_PLUS: [&str; 6] = [
    "+{0} g über Tag-Stand",
    "+{0} g above tag",
    "+{0} g sobre etiqueta",
    "+{0} g au-dessus du tag",
    "+{0} g oltre il tag",
    "+{0} g boven tag",
];
pub const NOTE_NO_CONTAINER: [&str; 6] = [
    "Leerspulengewicht unbekannt.",
    "Empty spool weight unknown.",
    "Peso de bobina vacía desconocido.",
    "Poids de bobine vide inconnu.",
    "Peso bobina vuota sconosciuto.",
    "Gewicht lege spoel onbekend.",
];
pub const NOTE_BELOW_CONTAINER: [&str; 6] = [
    "Die Waage zeigt weniger als die leere Spule.",
    "The scale reads less than the empty spool.",
    "La báscula marca menos que la bobina vacía.",
    "La balance affiche moins que la bobine vide.",
    "La bilancia segna meno della bobina vuota.",
    "De weegschaal geeft minder aan dan de lege spoel.",
];
pub const NOTE_PCT_OF: [&str; 6] = [
    "{0} % von {1} g{2}",
    "{0} % of {1} g{2}",
    "{0} % de {1} g{2}",
    "{0} % sur {1} g{2}",
    "{0} % di {1} g{2}",
    "{0} % van {1} g{2}",
];
pub const NOTE_BLANK_TAG: [&str; 6] = [
    "Auf dem Tag stehen noch keine Spulendaten. Unter „Tag beschreiben“ eintragen.",
    "No spool data on this tag yet. Fill it in under “Write tag”.",
    "Esta etiqueta aún no tiene datos. Rellénalos en «Grabar etiqueta».",
    "Aucune donnée de bobine sur ce tag. Renseignez-les sous « Écrire le tag ».",
    "Nessun dato bobina su questo tag. Compilali in «Scrivi tag».",
    "Nog geen spoelgegevens op deze tag. Vul ze in onder ‘Tag schrijven’.",
];
pub const NOTE_NO_SPOOL: [&str; 6] = [
    "Keine Spule mit Tag erkannt.",
    "No tagged spool detected.",
    "No se detectó ninguna bobina con etiqueta.",
    "Aucune bobine avec tag détectée.",
    "Nessuna bobina con tag rilevata.",
    "Geen spoel met tag herkend.",
];

// Tare & write prompts
pub const TARE_OK: [&str; 6] = [
    "Nullpunkt gesetzt und gespeichert.",
    "Zero set and saved.",
    "Cero ajustado y guardado.",
    "Zéro défini et enregistré.",
    "Zero impostato e salvato.",
    "Nulpunt gezet en opgeslagen.",
];
pub const TARE_NOT_STORED: [&str; 6] = [
    "Nullpunkt gesetzt, aber nicht gespeichert.",
    "Zero set, but could not be saved.",
    "Cero ajustado, pero no se pudo guardar.",
    "Zéro défini, mais non enregistré.",
    "Zero impostato, ma non salvato.",
    "Nulpunt gezet, maar niet opgeslagen.",
];
pub const TARE_TAG: [&str; 6] = [
    "Nullpunkt nicht gesetzt: Auf dem Teller liegt eine Spule.",
    "Zero not set: there is a spool on the plate.",
    "Cero no ajustado: hay una bobina en el plato.",
    "Zéro non défini : une bobine est sur le plateau.",
    "Zero non impostato: c’è una bobina sul piatto.",
    "Nulpunt niet gezet: er ligt een spoel op het plateau.",
];
pub const TARE_UNSTEADY: [&str; 6] = [
    "Nullpunkt nicht gesetzt: Die Waage wurde nicht ruhig.",
    "Zero not set: the scale did not settle.",
    "Cero no ajustado: la báscula no se estabilizó.",
    "Zéro non défini : la balance ne s’est pas stabilisée.",
    "Zero non impostato: la bilancia non si è stabilizzata.",
    "Nulpunt niet gezet: de weegschaal werd niet rustig.",
];
pub const TARE_CONFIRM: [&str; 6] = [
    "Teller leer? Das aktuelle Gewicht wird zum Nullpunkt.",
    "Plate empty? The current reading becomes zero.",
    "¿Plato vacío? El peso actual pasará a ser cero.",
    "Plateau vide ? Le poids actuel deviendra le zéro.",
    "Piatto vuoto? Il peso attuale diventerà lo zero.",
    "Plateau leeg? Het huidige gewicht wordt het nulpunt.",
];
pub const TARE_BUSY: [&str; 6] = [
    "Nullpunkt wird gesetzt …",
    "Setting zero …",
    "Poniendo a cero …",
    "Tarage en cours …",
    "Azzeramento in corso …",
    "Nulpunt zetten …",
];
pub const WRITE_CONFIRM_BOTH: [&str; 6] = [
    "{0} g Filament auf den Tag schreiben und an Spoolman senden?",
    "Write {0} g of filament to the tag and send to Spoolman?",
    "¿Grabar {0} g de filamento en la etiqueta y enviar a Spoolman?",
    "Écrire {0} g de filament sur le tag et envoyer à Spoolman ?",
    "Scrivere {0} g di filamento sul tag e inviare a Spoolman?",
    "{0} g filament op de tag schrijven en naar Spoolman sturen?",
];
pub const WRITE_CONFIRM_TAG: [&str; 6] = [
    "{0} g Filament auf den Tag schreiben?",
    "Write {0} g of filament to the tag?",
    "¿Grabar {0} g de filamento en la etiqueta?",
    "Écrire {0} g de filament sur le tag ?",
    "Scrivere {0} g di filamento sul tag?",
    "{0} g filament op de tag schrijven?",
];
pub const WRITE_CONFIRM_SM: [&str; 6] = [
    "Gewicht an Spoolman senden?",
    "Send weight to Spoolman?",
    "¿Enviar peso a Spoolman?",
    "Envoyer le poids à Spoolman ?",
    "Inviare il peso a Spoolman?",
    "Gewicht naar Spoolman sturen?",
];
pub const WRITE_BUSY: [&str; 6] = [
    "Wird gespeichert … Spule nicht bewegen.",
    "Saving … do not move the spool.",
    "Guardando … no muevas la bobina.",
    "Enregistrement … ne bougez pas la bobine.",
    "Salvataggio … non muovere la bobina.",
    "Bezig met opslaan … beweeg de spoel niet.",
];
pub const WAIT_SETTLE: [&str; 6] = [
    "Warte, bis die Waage ruhig ist … Spule nicht berühren.",
    "Waiting for the scale to settle … do not touch the spool.",
    "Esperando a que la báscula se estabilice … no toques la bobina.",
    "Attente de stabilisation de la balance … ne touchez pas la bobine.",
    "Attesa stabilizzazione bilancia … non toccare la bobina.",
    "Wachten tot de weegschaal rustig is … raak de spoel niet aan.",
];
pub const NOT_SETTLED: [&str; 6] = [
    "Die Waage wurde nicht ruhig. Liegt die Hand noch an der Spule?",
    "The scale did not settle. Is a hand still touching the spool?",
    "La báscula no se estabilizó. ¿Sigues tocando la bobina?",
    "La balance ne s’est pas stabilisée. Touchez-vous encore la bobine ?",
    "La bilancia non si è stabilizzata. Stai ancora toccando la bobina?",
    "De weegschaal werd niet rustig. Raakt je hand de spoel nog aan?",
];

// Header, faults & Spoolman lookup
pub const STATE_READY: [&str; 6] = ["Bereit", "Ready", "Lista", "Prête", "Pronta", "Gereed"];
pub const STATE_ERROR: [&str; 6] = ["Fehler", "Error", "Error", "Erreur", "Errore", "Fout"];
pub const DAYS: [&str; 6] = ["{0} Tage", "{0} days", "{0} días", "{0} jours", "{0} giorni", "{0} dagen"];
pub const SCALE_MISSING: [&str; 6] = [
    "Die Waage antwortet nicht. Kabel zur Waage prüfen.",
    "The scale does not answer. Check its cable.",
    "La báscula no responde. Revisa su cable.",
    "La balance ne répond pas. Vérifiez son câble.",
    "La bilancia non risponde. Controlla il cavo.",
    "De weegschaal antwoordt niet. Controleer de kabel.",
];
pub const NFC_MISSING: [&str; 6] = [
    "NFC-Leser nicht gefunden. Kabel prüfen, dann die Station neu starten.",
    "NFC reader not found. Check its cable, then restart the station.",
    "Lector NFC no encontrado. Revisa el cable y reinicia la estación.",
    "Lecteur NFC introuvable. Vérifiez le câble, puis redémarrez la station.",
    "Lettore NFC non trovato. Controlla il cavo, poi riavvia la stazione.",
    "NFC-lezer niet gevonden. Controleer de kabel en herstart het station.",
];
pub const BELOW_ZERO: [&str; 6] = [
    "Weit unter null: Teller leeren und Nullpunkt neu setzen.",
    "Far below zero: empty the plate and set the zero again.",
    "Muy por debajo de cero: vacía el plato y vuelve a poner a cero.",
    "Très en dessous de zéro : videz le plateau et refaites la tare.",
    "Molto sotto lo zero: svuota il piatto e azzera di nuovo.",
    "Ver onder nul: maak het plateau leeg en zet het nulpunt opnieuw.",
];
pub const RESTARTED: [&str; 6] = [
    "Die Station wurde neu gestartet. Bitte prüfen und noch einmal.",
    "The station restarted. Please check and try again.",
    "La estación se ha reiniciado. Compruébalo e inténtalo de nuevo.",
    "La station a redémarré. Vérifiez et réessayez.",
    "La stazione si è riavviata. Controlla e riprova.",
    "Het station is herstart. Controleer en probeer opnieuw.",
];
pub const SPOOL_NUM: [&str; 6] =
    ["Spule #{0}", "Spool #{0}", "Bobina #{0}", "Bobine #{0}", "Bobina #{0}", "Spoel #{0}"];
pub const SM_UNLINKED: [&str; 6] = [
    "Tag keiner Spule zugeordnet; unter „Tag beschreiben“ eine Spule wählen",
    "Tag not linked to a spool; pick one under “Write tag”",
    "Etiqueta sin bobina asignada; elige una en «Grabar etiqueta»",
    "Tag lié à aucune bobine ; choisissez-en une sous « Écrire le tag »",
    "Tag non collegato a nessuna bobina; scegline una in «Scrivi tag»",
    "Tag niet aan een spoel gekoppeld; kies er een onder ‘Tag schrijven’",
];
pub const SM_PENDING: [&str; 6] =
    ["wird abgefragt …", "checking …", "consultando …", "vérification …", "verifica in corso …", "opvragen …"];
pub const SM_FAILED: [&str; 6] =
    ["nicht erreichbar", "unreachable", "inaccesible", "injoignable", "irraggiungibile", "niet bereikbaar"];

// Spoolman measure results
pub const MEAS_REM: [&str; 6] = [
    "Spoolman: {0} g übrig.",
    "Spoolman: {0} g left.",
    "Spoolman: {0} g restantes.",
    "Spoolman : {0} g restants.",
    "Spoolman: {0} g rimasti.",
    "Spoolman: {0} g over.",
];
pub const MEAS_OK: [&str; 6] = [
    "Spoolman: Gewicht übernommen.",
    "Spoolman: weight saved.",
    "Spoolman: peso guardado.",
    "Spoolman : poids enregistré.",
    "Spoolman: peso salvato.",
    "Spoolman: gewicht opgeslagen.",
];
pub const MEAS_PENDING: [&str; 6] = [
    "Spoolman: wird gesendet …",
    "Spoolman: sending …",
    "Spoolman: enviando …",
    "Spoolman : envoi …",
    "Spoolman: invio …",
    "Spoolman: verzenden …",
];
pub const MEAS_NOT_LINKED: [&str; 6] = [
    "Spoolman: Tag mit keiner Spule verknüpft.",
    "Spoolman: tag is not linked to any spool.",
    "Spoolman: etiqueta sin bobina vinculada.",
    "Spoolman : tag lié à aucune bobine.",
    "Spoolman: tag non collegato a nessuna bobina.",
    "Spoolman: tag aan geen enkele spoel gekoppeld.",
];
pub const MEAS_NO_TAG: [&str; 6] = [
    "Spoolman: kein Tag auf der Waage.",
    "Spoolman: no tag on the scale.",
    "Spoolman: no hay etiqueta en la báscula.",
    "Spoolman : aucun tag sur la balance.",
    "Spoolman: nessun tag sulla bilancia.",
    "Spoolman: geen tag op de weegschaal.",
];
pub const MEAS_NO_WEIGHT: [&str; 6] = [
    "Spoolman: noch kein Gewicht gemessen.",
    "Spoolman: no weight measured yet.",
    "Spoolman: aún no hay peso medido.",
    "Spoolman : aucun poids mesuré.",
    "Spoolman: nessun peso misurato.",
    "Spoolman: nog geen gewicht gemeten.",
];
pub const MEAS_UNSTEADY: [&str; 6] = [
    "Spoolman: Gewicht nicht ruhig, nicht gesendet.",
    "Spoolman: weight not steady, not sent.",
    "Spoolman: peso inestable, no enviado.",
    "Spoolman : poids instable, non envoyé.",
    "Spoolman: peso instabile, non inviato.",
    "Spoolman: gewicht niet stabiel, niet verzonden.",
];
pub const MEAS_OFFLINE: [&str; 6] = [
    "Spoolman: Station ohne Netz.",
    "Spoolman: station offline.",
    "Spoolman: estación sin red.",
    "Spoolman : station hors ligne.",
    "Spoolman: stazione offline.",
    "Spoolman: station offline.",
];
pub const MEAS_UNREACHABLE: [&str; 6] = [
    "Spoolman: nicht erreichbar.",
    "Spoolman: unreachable.",
    "Spoolman: inaccesible.",
    "Spoolman : injoignable.",
    "Spoolman: irraggiungibile.",
    "Spoolman: niet bereikbaar.",
];
pub const MEAS_HTTP_ERR: [&str; 6] = [
    "Spoolman: hat das Gewicht abgelehnt.",
    "Spoolman: rejected the weight.",
    "Spoolman: rechazó el peso.",
    "Spoolman : a refusé le poids.",
    "Spoolman: peso rifiutato.",
    "Spoolman: weigerde het gewicht.",
];
pub const MEAS_OTHER: [&str; 6] = [
    "Spoolman: nicht gesendet ({0}).",
    "Spoolman: not sent ({0}).",
    "Spoolman: no enviado ({0}).",
    "Spoolman : non envoyé ({0}).",
    "Spoolman: non inviato ({0}).",
    "Spoolman: niet verzonden ({0}).",
];

// Tag write results
pub const W_WRITTEN: [&str; 6] = [
    "Auf den Tag geschrieben: {0} g übrig.",
    "Written to tag: {0} g left.",
    "Grabado en la etiqueta: {0} g restantes.",
    "Écrit sur le tag : {0} g restants.",
    "Scritto sul tag: {0} g rimasti.",
    "Op tag geschreven: {0} g over.",
];
pub const W_NO_READER: [&str; 6] = [
    "NFC-Leser nicht verfügbar.",
    "NFC reader unavailable.",
    "Lector NFC no disponible.",
    "Lecteur NFC indisponible.",
    "Lettore NFC non disponibile.",
    "NFC-lezer niet beschikbaar.",
];
pub const W_NO_TAG: [&str; 6] = [
    "Kein Tag auf der Waage.",
    "No tag on the scale.",
    "No hay etiqueta en la báscula.",
    "Aucun tag sur la balance.",
    "Nessun tag sulla bilancia.",
    "Geen tag op de weegschaal.",
];
pub const W_TAG_GONE: [&str; 6] = [
    "Tag nicht gefunden, Spule ruhig hinlegen und noch einmal.",
    "Tag lost, place the spool steadily and try again.",
    "Etiqueta no encontrada, coloca la bobina quieta y reintenta.",
    "Tag introuvable, posez bien la bobine et réessayez.",
    "Tag non trovato, posa ferma la bobina e riprova.",
    "Tag niet gevonden, leg de spoel rustig neer en probeer opnieuw.",
];
pub const W_NO_DATA: [&str; 6] = [
    "Auf dem Tag stehen noch keine Spulendaten.",
    "No spool data on this tag yet.",
    "Esta etiqueta aún no tiene datos de bobina.",
    "Aucune donnée de bobine sur ce tag.",
    "Nessun dato bobina su questo tag.",
    "Er staan nog geen spoelgegevens op de tag.",
];
pub const W_NO_FULL: [&str; 6] = [
    "Vollgewicht unbekannt.",
    "Full weight unknown.",
    "Peso lleno desconocido.",
    "Poids plein inconnu.",
    "Peso pieno sconosciuto.",
    "Volgewicht onbekend.",
];
pub const W_NO_WEIGHT: [&str; 6] = [
    "Noch kein Gewicht gemessen.",
    "No weight measured yet.",
    "Aún no se ha medido ningún peso.",
    "Aucun poids mesuré pour l’instant.",
    "Nessun peso ancora misurato.",
    "Nog geen gewicht gemeten.",
];
pub const W_UNSTEADY: [&str; 6] = [
    "Gewicht nicht ruhig, bitte noch einmal.",
    "Weight not steady, please try again.",
    "Peso inestable, inténtalo de nuevo.",
    "Poids instable, veuillez réessayer.",
    "Peso instabile, riprova.",
    "Gewicht niet stabiel, probeer opnieuw.",
];
pub const W_NO_AUX: [&str; 6] = [
    "Der Tag hat keinen Bereich für das Restgewicht.",
    "This tag has no section for remaining weight.",
    "La etiqueta no tiene sección para el peso restante.",
    "Ce tag n’a pas de section pour le poids restant.",
    "Il tag non ha una sezione per il peso residuo.",
    "Deze tag heeft geen sectie voor het restgewicht.",
];
pub const W_AUX_FULL: [&str; 6] = [
    "Der Bereich für das Restgewicht auf dem Tag ist voll.",
    "The remaining-weight section on the tag is full.",
    "La sección de peso restante de la etiqueta está llena.",
    "La section de poids restant du tag est pleine.",
    "La sezione del peso residuo sul tag è piena.",
    "De sectie voor restgewicht op de tag is vol.",
];
pub const W_READ_FAILED: [&str; 6] = [
    "Tag konnte nicht gelesen werden.",
    "Could not read the tag.",
    "No se pudo leer la etiqueta.",
    "Impossible de lire le tag.",
    "Impossibile leggere il tag.",
    "Kon de tag niet lezen.",
];
pub const W_WRITE_FAILED: [&str; 6] = [
    "Schreiben fehlgeschlagen, Spule ruhig liegen lassen und noch einmal.",
    "Write failed, keep the spool steady and try again.",
    "Error al grabar, deja la bobina quieta e inténtalo de nuevo.",
    "Échec d’écriture, laissez la bobine immobile et réessayez.",
    "Scrittura fallita, lascia ferma la bobina e riprova.",
    "Schrijven mislukt, laat de spoel rustig liggen en probeer opnieuw.",
];
pub const W_VERIFY_FAILED: [&str; 6] = [
    "Prüfen nach dem Schreiben fehlgeschlagen, bitte noch einmal.",
    "Read-back verification failed, please try again.",
    "Falló la verificación tras grabar, inténtalo de nuevo.",
    "La vérification après écriture a échoué, veuillez réessayer.",
    "Verifica dopo la scrittura fallita, riprova.",
    "Controle na het schrijven mislukt, probeer opnieuw.",
];
pub const W_OTHER: [&str; 6] = [
    "Nicht geschrieben ({0}).",
    "Not written ({0}).",
    "No grabado ({0}).",
    "Non écrit ({0}).",
    "Non scritto ({0}).",
    "Niet geschreven ({0}).",
];
pub const W_NONE: [&str; 6] =
    ["Nicht geschrieben.", "Not written.", "No grabado.", "Non écrit.", "Non scritto.", "Niet geschreven."];

// Picker
pub const PICK_CHOOSE: [&str; 6] =
    ["Spule wählen …", "Choose spool …", "Elegir bobina …", "Choisir une bobine …", "Scegli bobina …", "Kies spoel …"];
pub const PICK_EMPTY: [&str; 6] = [
    "Keine Spule gefunden.",
    "No spool found.",
    "No se encontró ninguna bobina.",
    "Aucune bobine trouvée.",
    "Nessuna bobina trovata.",
    "Geen spoel gevonden.",
];

// Form
pub const F_LINKED_HEAD: [&str; 6] =
    ["Tag verknüpft mit", "Tag linked to", "Etiqueta vinculada a", "Tag lié à", "Tag collegato a", "Tag gekoppeld aan"];
pub const F_FILLED_HEAD: [&str; 6] =
    ["Übernommen aus", "Loaded from", "Cargado de", "Chargé depuis", "Caricato da", "Overgenomen uit"];
pub const F_SM_COUNTED: [&str; 6] = [
    " (Spoolman zählt {0} g)",
    " (Spoolman counts {0} g)",
    " (Spoolman cuenta {0} g)",
    " (Spoolman compte {0} g)",
    " (Spoolman conta {0} g)",
    " (Spoolman telt {0} g)",
];
pub const F_FILLED_SCALE: [&str; 6] = [
    "{0} Filament übrig von der Waage: {1} g{2}. Werte prüfen und auf den Tag schreiben.",
    "{0} Filament left from scale: {1} g{2}. Check the values and write to the tag.",
    "{0} Filamento restante de la báscula: {1} g{2}. Revisa los valores y graba la etiqueta.",
    "{0} Filament restant selon la balance : {1} g{2}. Vérifiez les valeurs et écrivez sur le tag.",
    "{0} Filamento rimasto dalla bilancia: {1} g{2}. Controlla i valori e scrivi sul tag.",
    "{0} Filament over van weegschaal: {1} g{2}. Controleer de waarden en schrijf naar de tag.",
];
pub const F_FILLED_UNSETTLED: [&str; 6] = [
    "{0} Die Waage wurde nicht ruhig, „Filament übrig“ ist Spoolmans Zählung. Später „Von der Waage“.",
    "{0} Scale did not settle; “Filament left” uses Spoolman’s count. Click “From scale” later.",
    "{0} La báscula no se estabilizó; «Filamento restante» usa el conteo de Spoolman. Pulsa «De la báscula» después.",
    "{0} Balance instable ; « Filament restant » vient de Spoolman. Cliquez sur « De la balance » plus tard.",
    "{0} Bilancia instabile; «Filamento rimasto» usa il valore di Spoolman. Usa «Dalla bilancia» più tardi.",
    "{0} Weegschaal niet rustig; ‘Filament over’ gebruikt Spoolmans telling. Klik later op ‘Van weegschaal’.",
];
pub const F_FILLED_CHECK: [&str; 6] = [
    "{0} Werte prüfen und auf den Tag schreiben.",
    "{0} Check the values and write to the tag.",
    "{0} Revisa los valores y graba en la etiqueta.",
    "{0} Vérifiez les valeurs et écrivez sur le tag.",
    "{0} Controlla i valori e scrivi sul tag.",
    "{0} Controleer de waarden en schrijf op de tag.",
];
pub const F_A_FILAMENT: [&str; 6] =
    ["einem Filament", "a filament", "un filamento", "un filament", "un filamento", "een filament"];
pub const F_CONFLICT_Q: [&str; 6] = [
    "Dieser Tag gehört in Spoolman zu {0}. Zu Spule #{1} umhängen?",
    "This tag belongs to {0} in Spoolman. Move it to spool #{1}?",
    "Esta etiqueta pertenece a {0} en Spoolman. ¿Moverla a la bobina #{1}?",
    "Ce tag appartient à {0} dans Spoolman. Le déplacer vers la bobine #{1} ?",
    "Questo tag appartiene a {0} in Spoolman. Spostarlo alla bobina #{1}?",
    "Deze tag hoort in Spoolman bij {0}. Verplaatsen naar spoel #{1}?",
];
pub const F_CONFLICT_KEPT: [&str; 6] = [
    "Nichts geändert, der Tag bleibt bei {0}.",
    "Nothing changed, the tag stays with {0}.",
    "Sin cambios, la etiqueta sigue en {0}.",
    "Aucun changement, le tag reste sur {0}.",
    "Nessuna modifica, il tag resta su {0}.",
    "Niets gewijzigd, de tag blijft bij {0}.",
];
pub const F_NEED_TAG: [&str; 6] = [
    "Zum Schreiben eine Spule mit Tag auflegen.",
    "Place a tagged spool on the scale to write.",
    "Coloca una bobina con etiqueta para grabar.",
    "Posez une bobine avec tag pour écrire.",
    "Posa una bobina con tag per scrivere.",
    "Leg een spoel met tag op de weegschaal om te schrijven.",
];
pub const F_PROTECTED_SHORT: [&str; 6] = [
    "Dieser Tag ist schreibgeschützt (Hersteller-Tag). Das Restgewicht oben kann trotzdem gespeichert werden.",
    "This tag is write-protected (vendor tag). You can still save the remaining weight above.",
    "Esta etiqueta está protegida contra escritura (de fábrica). Aún puedes guardar el peso restante arriba.",
    "Ce tag est protégé en écriture (tag fabricant). Vous pouvez quand même enregistrer le poids restant ci-dessus.",
    "Questo tag è protetto da scrittura (del produttore). Puoi comunque salvare il peso residuo in alto.",
    "Deze tag is tegen schrijven beveiligd (fabrikanttag). Je kunt het restgewicht hierboven nog wel opslaan.",
];
pub const F_LOADING_LIST: [&str; 6] = [
    "Liste wird geladen …",
    "Loading list …",
    "Cargando lista …",
    "Chargement de la liste …",
    "Caricamento elenco …",
    "Lijst laden …",
];
pub const F_SPOOL_NR: [&str; 6] = ["Spule Nr.", "Spool #", "Bobina n.º", "Bobine n°", "Bobina n.", "Spoel nr."];
pub const F_SPOOL_WORD: [&str; 6] = ["Spule", "Spool", "Bobina", "Bobine", "Bobina", "Spoel"];
pub const F_FROM_TAG_OK: [&str; 6] = [
    "Vom Tag übernommen.",
    "Loaded from tag.",
    "Cargado desde la etiqueta.",
    "Chargé depuis le tag.",
    "Caricato dal tag.",
    "Overgenomen van tag.",
];
pub const F_CLEARED: [&str; 6] = [
    "Formular geleert.",
    "Form cleared.",
    "Formulario vaciado.",
    "Formulaire effacé.",
    "Modulo svuotato.",
    "Formulier gewist.",
];
pub const F_TPL_CHOOSE: [&str; 6] = [
    "Vorlage wählen …",
    "Choose template …",
    "Elegir plantilla …",
    "Choisir un modèle …",
    "Scegli modello …",
    "Kies sjabloon …",
];
pub const F_TPL_NEED: [&str; 6] = [
    "Für eine Vorlage bitte mindestens Hersteller, Material oder Typ eintragen.",
    "Enter at least brand, material or type to save a template.",
    "Introduce al menos fabricante, material o tipo para guardar una plantilla.",
    "Saisissez au moins le fabricant, le matériau ou le type pour enregistrer un modèle.",
    "Inserisci almeno produttore, materiale o tipo per salvare un modello.",
    "Vul minstens fabrikant, materiaal of type in om een sjabloon op te slaan.",
];
pub const F_TPL_SAVED: [&str; 6] = [
    "Vorlage „{0}“ gemerkt.",
    "Template “{0}” saved.",
    "Plantilla «{0}» guardada.",
    "Modèle « {0} » enregistré.",
    "Modello «{0}» salvato.",
    "Sjabloon ‘{0}’ opgeslagen.",
];
pub const F_TPL_LOADED: [&str; 6] = [
    "Vorlage „{0}“ geladen.",
    "Template “{0}” loaded.",
    "Plantilla «{0}» cargada.",
    "Modèle « {0} » chargé.",
    "Modello «{0}» caricato.",
    "Sjabloon ‘{0}’ geladen.",
];
pub const F_TPL_DELETED: [&str; 6] = [
    "Vorlage „{0}“ gelöscht.",
    "Template “{0}” deleted.",
    "Plantilla «{0}» eliminada.",
    "Modèle « {0} » supprimé.",
    "Modello «{0}» eliminato.",
    "Sjabloon ‘{0}’ verwijderd.",
];
pub const F_HINT_NO_TAG: [&str; 6] = [
    "Spule mit Tag auflegen, dann ihre Spule in Spoolman wählen.",
    "Place a tagged spool on the scale, then pick its spool in Spoolman.",
    "Coloca la bobina con etiqueta y elige su bobina en Spoolman.",
    "Posez une bobine avec tag, puis choisissez sa bobine dans Spoolman.",
    "Posa una bobina con tag, poi scegli la sua bobina in Spoolman.",
    "Leg een spoel met tag neer en kies daarna de spoel in Spoolman.",
];
pub const F_HINT_SAME: [&str; 6] = [
    "Tag gehört zu Spule #{0}. „Übernehmen“ füllt das Formular mit ihren Werten.",
    "Tag belongs to spool #{0}. “Apply” fills the form with its values.",
    "La etiqueta pertenece a la bobina #{0}. «Aplicar» rellena el formulario con sus datos.",
    "Le tag appartient à la bobine #{0}. « Appliquer » remplit le formulaire avec ses valeurs.",
    "Il tag appartiene alla bobina #{0}. «Applica» compila il modulo con i suoi valori.",
    "Tag hoort bij spoel #{0}. ‘Overnemen’ vult het formulier met de gegevens.",
];
pub const F_HINT_DIFF: [&str; 6] = [
    "Tag gehört zu Spule #{0}. „Verknüpfen“ hängt ihn an die eingegebene Spule.",
    "Tag belongs to spool #{0}. “Link” moves it to the entered spool.",
    "La etiqueta pertenece a la bobina #{0}. «Vincular» la asigna a la bobina indicada.",
    "Le tag appartient à la bobine #{0}. « Lier » l’attache à la bobine saisie.",
    "Il tag appartiene alla bobina #{0}. «Collega» lo associa alla bobina inserita.",
    "Tag hoort bij spoel #{0}. ‘Koppelen’ hangt hem aan de gekozen spoel.",
];
pub const F_HINT_UNLINKED: [&str; 6] = [
    "Tag noch keiner Spule zugeordnet. Spule wählen und „Verknüpfen“.",
    "Tag not linked to any spool yet. Pick a spool and click “Link”.",
    "Etiqueta sin bobina asignada. Elige una bobina y pulsa «Vincular».",
    "Tag lié à aucune bobine. Choisissez une bobine et cliquez sur « Lier ».",
    "Tag non ancora collegato. Scegli una bobina e clicca su «Collega».",
    "Tag nog aan geen spoel gekoppeld. Kies een spoel en klik op ‘Koppelen’.",
];
pub const F_HINT_ASKING: [&str; 6] = [
    "Spoolman wird gefragt …",
    "Querying Spoolman …",
    "Consultando Spoolman …",
    "Interrogation de Spoolman …",
    "Interrogazione di Spoolman …",
    "Spoolman opvragen …",
];
pub const F_HINT_UNREACH: [&str; 6] = [
    "Spoolman nicht erreichbar. Eine Nummer lässt sich trotzdem versuchen.",
    "Spoolman unreachable. You can still try entering a number.",
    "Spoolman inaccesible. Aún puedes probar con un número.",
    "Spoolman injoignable. Vous pouvez tout de même essayer un numéro.",
    "Spoolman irraggiungibile. Puoi comunque provare con un numero.",
    "Spoolman niet bereikbaar. Je kunt toch een nummer proberen.",
];
pub const F_CHOOSE_SPOOL_ERR: [&str; 6] = [
    "Bitte eine Spule wählen.",
    "Please choose a spool.",
    "Por favor, elige una bobina.",
    "Veuillez choisir une bobine.",
    "Scegli una bobina.",
    "Kies een spoel.",
];
pub const F_WEIGHED_EMPTY: [&str; 6] = [
    "Leerspule: {0} g gewogen. Jetzt die Spule mit dem Tag auflegen.",
    "Empty spool: weighed {0} g. Now place the tagged spool on the scale.",
    "Bobina vacía: {0} g medidos. Ahora coloca la bobina con etiqueta.",
    "Bobine vide : {0} g pesés. Posez maintenant la bobine avec le tag.",
    "Bobina vuota: pesati {0} g. Ora posa la bobina con il tag.",
    "Lege spoel: {0} g gewogen. Leg nu de spoel met tag op de weegschaal.",
];
pub const F_SCALE_EMPTY: [&str; 6] = [
    "Die Waage ist leer, bitte die leere Spule auflegen.",
    "The scale is empty, please place the empty spool on it.",
    "La báscula está vacía, coloca la bobina vacía encima.",
    "La balance est vide, posez la bobine vide dessus.",
    "La bilancia è vuota, posa la bobina vuota sopra.",
    "De weegschaal is leeg, leg de lege spoel erop.",
];
pub const F_NEED_EMPTY: [&str; 6] = [
    "Erst das Leerspulengewicht eintragen oder wiegen.",
    "Enter or weigh the empty spool weight first.",
    "Primero introduce o pesa la bobina vacía.",
    "Saisissez ou pesez d’abord la bobine vide.",
    "Inserisci o pesa prima la bobina vuota.",
    "Vul eerst het gewicht van de lege spoel in of weeg hem.",
];
pub const F_FROM_SCALE_OK: [&str; 6] = [
    "Filament übrig von der Waage: {0} g.",
    "Filament left from scale: {0} g.",
    "Filamento restante de la báscula: {0} g.",
    "Filament restant selon la balance : {0} g.",
    "Filamento rimasto dalla bilancia: {0} g.",
    "Filament over van weegschaal: {0} g.",
];
pub const F_SUGGEST_RANGE: [&str; 6] = [
    "SpoolmanDB: meist {0} g, Spanne {1}–{2} g",
    "SpoolmanDB: usually {0} g, range {1}–{2} g",
    "SpoolmanDB: suele ser {0} g, rango {1}–{2} g",
    "SpoolmanDB : souvent {0} g, plage {1}–{2} g",
    "SpoolmanDB: di solito {0} g, intervallo {1}–{2} g",
    "SpoolmanDB: meestal {0} g, bereik {1}–{2} g",
];
pub const F_UNNAMED: [&str; 6] = ["ohne Namen", "unnamed", "sin nombre", "sans nom", "senza nome", "zonder naam"];
pub const F_SUM_FULL: [&str; 6] =
    ["{0} g voll", "{0} g full", "{0} g llena", "{0} g pleine", "{0} g piena", "{0} g vol"];
pub const F_SUM_EMPTY: [&str; 6] = [
    "Leerspule {0} g",
    "empty spool {0} g",
    "bobina vacía {0} g",
    "bobine vide {0} g",
    "bobina vuota {0} g",
    "lege spoel {0} g",
];
pub const F_SUM_REST: [&str; 6] =
    ["{0} g übrig", "{0} g left", "{0} g restantes", "{0} g restants", "{0} g rimasti", "{0} g over"];
pub const F_OVERWRITE_Q: [&str; 6] = [
    "Tag neu beschreiben?\n\n{0}\n\nWas bisher auf dem Tag steht, wird überschrieben.",
    "Write new tag data?\n\n{0}\n\nExisting data on the tag will be overwritten.",
    "¿Grabar la etiqueta de nuevo?\n\n{0}\n\nSe sobrescribirán los datos actuales de la etiqueta.",
    "Réécrire le tag ?\n\n{0}\n\nLes données actuelles du tag seront écrasées.",
    "Riscrivere il tag?\n\n{0}\n\nI dati attualmente sul tag verranno sovrascritti.",
    "Tag opnieuw beschrijven?\n\n{0}\n\nBestaande gegevens op de tag worden overschreven.",
];
pub const F_CHANGE_Q: [&str; 6] = [
    "Tag ändern?\n\n{0}\n\nWas das Formular nicht enthält, bleibt auf dem Tag.",
    "Change the tag?\n\n{0}\n\nWhatever the form does not contain stays on the tag.",
    "¿Cambiar la etiqueta?\n\n{0}\n\nLo que no está en el formulario se conserva en la etiqueta.",
    "Modifier le tag ?\n\n{0}\n\nCe que le formulaire ne contient pas reste sur le tag.",
    "Modificare il tag?\n\n{0}\n\nCiò che il modulo non contiene resta sul tag.",
    "Tag wijzigen?\n\n{0}\n\nWat niet in het formulier staat, blijft op de tag.",
];
pub const F_REPLACE_Q: [&str; 6] = [
    "Tag neu beschreiben?\n\n{0}\n\nDas ist ein anderes Filament: Alle bisherigen Daten auf dem Tag werden ersetzt.",
    "Write new tag data?\n\n{0}\n\nThis is a different filament: all existing data on the tag will be replaced.",
    "¿Grabar la etiqueta de nuevo?\n\n{0}\n\nEs otro filamento: se reemplazarán todos los datos actuales de la etiqueta.",
    "Réécrire le tag ?\n\n{0}\n\nC’est un autre filament : toutes les données actuelles du tag seront remplacées.",
    "Riscrivere il tag?\n\n{0}\n\nÈ un altro filamento: tutti i dati attuali sul tag verranno sostituiti.",
    "Tag opnieuw beschrijven?\n\n{0}\n\nDit is een ander filament: alle bestaande gegevens op de tag worden vervangen.",
];
pub const F_OTHER_SPOOL: [&str; 6] = [
    "Im Formular stehen noch die Daten einer anderen Spule.",
    "The form still holds the data of another spool.",
    "El formulario aún contiene los datos de otra bobina.",
    "Le formulaire contient encore les données d’une autre bobine.",
    "Il modulo contiene ancora i dati di un’altra bobina.",
    "In het formulier staan nog de gegevens van een andere spoel.",
];
pub const P_OTHER_TAG: [&str; 6] = [
    "Nicht geschrieben: Auf der Waage liegt inzwischen eine andere Spule.",
    "Not written: another spool is on the scale by now.",
    "No grabado: ahora hay otra bobina en la báscula.",
    "Non écrit : une autre bobine est désormais sur la balance.",
    "Non scritto: ora sulla bilancia c’è un’altra bobina.",
    "Niet geschreven: er ligt inmiddels een andere spoel op de weegschaal.",
];
pub const F_WRITING: [&str; 6] = [
    "Wird geschrieben … Spule nicht bewegen.",
    "Writing … do not move the spool.",
    "Grabando … no muevas la bobina.",
    "Écriture … ne bougez pas la bobine.",
    "Scrittura … non muovere la bobina.",
    "Bezig met schrijven … beweeg de spoel niet.",
];
pub const P_WRITTEN_REM: [&str; 6] = [
    "Tag beschrieben: {0} g übrig.",
    "Tag written: {0} g left.",
    "Etiqueta grabada: {0} g restantes.",
    "Tag écrit : {0} g restants.",
    "Tag scritto: {0} g rimasti.",
    "Tag geschreven: {0} g over.",
];
pub const P_WRITTEN: [&str; 6] =
    ["Tag beschrieben.", "Tag written.", "Etiqueta grabada.", "Tag écrit.", "Tag scritto.", "Tag geschreven."];
pub const P_PROTECTED: [&str; 6] = [
    "Der Tag ist schreibgeschützt (Hersteller-Tag). Nur das Restgewicht kann gespeichert werden.",
    "This tag is write-protected (vendor tag). Only the remaining weight can be saved.",
    "Esta etiqueta está protegida (de fábrica). Solo se puede guardar el peso restante.",
    "Ce tag est protégé en écriture (tag fabricant). Seul le poids restant peut être enregistré.",
    "Il tag è protetto da scrittura (del produttore). Si può salvare solo il peso residuo.",
    "De tag is tegen schrijven beveiligd (fabrikanttag). Alleen het restgewicht kan worden opgeslagen.",
];
pub const P_NO_FIT: [&str; 6] = [
    "Die Daten passen nicht auf den Tag.",
    "The data does not fit on the tag.",
    "Los datos no caben en la etiqueta.",
    "Les données ne tiennent pas sur le tag.",
    "I dati non entrano nel tag.",
    "De gegevens passen niet op de tag.",
];
pub const FILL_NOT_LINKED: [&str; 6] = [
    "Tag mit keiner Spule verknüpft. Spule wählen und „Verknüpfen“.",
    "Tag not linked to a spool. Pick a spool and click “Link”.",
    "Etiqueta sin bobina vinculada. Elige una bobina y pulsa «Vincular».",
    "Tag lié à aucune bobine. Choisissez une bobine et cliquez sur « Lier ».",
    "Tag non collegato. Scegli una bobina e clicca su «Collega».",
    "Tag aan geen spoel gekoppeld. Kies een spoel en klik op ‘Koppelen’.",
];
pub const FILL_NO_SPOOL: [&str; 6] = [
    "Diese Spule gibt es in Spoolman nicht.",
    "This spool does not exist in Spoolman.",
    "Esa bobina no existe en Spoolman.",
    "Cette bobine n’existe pas dans Spoolman.",
    "Questa bobina non esiste in Spoolman.",
    "Deze spoel bestaat niet in Spoolman.",
];
pub const FILL_NOT_CFG: [&str; 6] = [
    "Keine Spoolman-Adresse eingestellt.",
    "No Spoolman address configured.",
    "No hay dirección de Spoolman configurada.",
    "Aucune adresse Spoolman configurée.",
    "Nessun indirizzo Spoolman configurato.",
    "Geen Spoolman-adres ingesteld.",
];
pub const FILL_OFFLINE: [&str; 6] = [
    "Station ohne Netz.",
    "Station offline.",
    "Estación sin red.",
    "Station hors ligne.",
    "Stazione offline.",
    "Station offline.",
];
pub const FILL_UNREACH: [&str; 6] = [
    "Spoolman nicht erreichbar.",
    "Spoolman unreachable.",
    "Spoolman inaccesible.",
    "Spoolman injoignable.",
    "Spoolman irraggiungibile.",
    "Spoolman niet bereikbaar.",
];
pub const FILL_HTTP_ERR: [&str; 6] = [
    "Spoolman hat die Spule nicht geliefert.",
    "Spoolman did not return the spool.",
    "Spoolman no devolvió la bobina.",
    "Spoolman n’a pas renvoyé la bobine.",
    "Spoolman non ha restituito la bobina.",
    "Spoolman leverde de spoel niet.",
];
pub const FILL_NO_DATA: [&str; 6] = [
    "Spoolman lieferte keine lesbaren Spulendaten.",
    "Spoolman returned no readable spool data.",
    "Spoolman no devolvió datos legibles de la bobina.",
    "Spoolman n’a renvoyé aucune donnée lisible.",
    "Spoolman non ha restituito dati leggibili.",
    "Spoolman gaf geen leesbare spoelgegevens terug.",
];
pub const FILL_OTHER: [&str; 6] = [
    "Nichts aus Spoolman ({0}).",
    "Nothing from Spoolman ({0}).",
    "Sin respuesta de Spoolman ({0}).",
    "Rien reçu de Spoolman ({0}).",
    "Nessun dato da Spoolman ({0}).",
    "Niets van Spoolman ({0}).",
];

// Settings & calibration
pub const NONE_WORD: [&str; 6] = ["keins", "none", "ninguno", "aucun", "nessuno", "geen"];
pub const CAL_TAG_CAL: [&str; 6] = ["kalibriert", "calibrated", "calibrada", "calibrée", "calibrata", "gekalibreerd"];
pub const CAL_TAG_DEF: [&str; 6] =
    ["Standardwert", "default", "valor por defecto", "par défaut", "predefinito", "standaardwaarde"];
pub const SAVING: [&str; 6] =
    ["Wird gespeichert …", "Saving …", "Guardando …", "Enregistrement …", "Salvataggio …", "Opslaan …"];
pub const SAVED: [&str; 6] = ["Gespeichert.", "Saved.", "Guardado.", "Enregistré.", "Salvato.", "Opgeslagen."];
pub const BAD_ADDR: [&str; 6] = [
    "Adresse nicht verstanden: z. B. https://spoolman.example.com oder http://192.168.1.10:7912.",
    "Address not understood: e.g. https://spoolman.example.com or http://192.168.1.10:7912.",
    "Dirección no válida: p. ej. https://spoolman.example.com o http://192.168.1.10:7912.",
    "Adresse non reconnue : ex. https://spoolman.example.com ou http://192.168.1.10:7912.",
    "Indirizzo non valido: es. https://spoolman.example.com o http://192.168.1.10:7912.",
    "Adres niet begrepen: bijv. https://spoolman.example.com of http://192.168.1.10:7912.",
];
pub const CAL_RANGE_ERR: [&str; 6] = [
    "Bitte ein Referenzgewicht zwischen 50 g und 5000 g eingeben.",
    "Please enter a reference weight between 50 g and 5000 g.",
    "Introduce un peso de referencia entre 50 g y 5000 g.",
    "Veuillez saisir un poids de référence entre 50 g et 5000 g.",
    "Inserisci un peso di riferimento tra 50 g e 5000 g.",
    "Vul een referentiegewicht tussen 50 g en 5000 g in.",
];
pub const CAL_CONFIRM: [&str; 6] = [
    "Waage auf {0} g kalibrieren?\n\nDer Nullpunkt muss vorher mit leerem Teller gesetzt worden sein und das {0}-g-Gewicht ruhig aufliegen.",
    "Calibrate scale to {0} g?\n\nZero must have been set with an empty plate first, and the {0} g weight must sit steadily on it.",
    "¿Calibrar la báscula a {0} g?\n\nDebes haber puesto el cero con el plato vacío y dejar quieto el peso de {0} g.",
    "Calibrer la balance à {0} g ?\n\nLe zéro doit d’abord avoir été fait à vide et le poids de {0} g doit être bien stable.",
    "Calibrare la bilancia a {0} g?\n\nLo zero deve essere stato impostato a piatto vuoto e il peso da {0} g deve stare fermo.",
    "Weegschaal kalibreren op {0} g?\n\nHet nulpunt moet eerst met leeg plateau zijn gezet en het gewicht van {0} g moet rustig liggen.",
];
pub const CAL_BUSY: [&str; 6] = [
    "Wird kalibriert … Gewicht ruhig liegen lassen.",
    "Calibrating … keep the weight steady.",
    "Calibrando … deja el peso quieto.",
    "Calibration … laissez le poids immobile.",
    "Calibrazione … lascia fermo il peso.",
    "Kalibreren … laat het gewicht rustig liggen.",
];
pub const CAL_RESET_Q: [&str; 6] = [
    "Kalibrierung auf den Standardwert (-182,7 Counts/g) zurücksetzen?",
    "Reset calibration to default (-182.7 counts/g)?",
    "¿Restablecer la calibración al valor por defecto (-182,7 counts/g)?",
    "Réinitialiser la calibration par défaut (-182,7 counts/g) ?",
    "Ripristinare la calibrazione al valore predefinito (-182,7 counts/g)?",
    "Kalibratie terugzetten naar standaardwaarde (-182,7 counts/g)?",
];
pub const CAL_RESET_BUSY: [&str; 6] =
    ["Wird zurückgesetzt …", "Resetting …", "Restableciendo …", "Réinitialisation …", "Ripristino …", "Resetten …"];
pub const CAL_RESET_OK: [&str; 6] = [
    "Kalibrierung auf Standardwert zurückgesetzt.",
    "Calibration reset to default.",
    "Calibración restablecida al valor por defecto.",
    "Calibration réinitialisée par défaut.",
    "Calibrazione ripristinata al valore predefinito.",
    "Kalibratie teruggezet naar standaardwaarde.",
];
pub const CAL_OK_FMT: [&str; 6] = [
    "Kalibriert und gespeichert ({0} Counts/g).",
    "Calibrated and saved ({0} counts/g).",
    "Calibrada y guardada ({0} counts/g).",
    "Calibrée et enregistrée ({0} counts/g).",
    "Calibrata e salvata ({0} counts/g).",
    "Gekalibreerd en opgeslagen ({0} counts/g).",
];
pub const CAL_OK: [&str; 6] = [
    "Kalibriert und gespeichert.",
    "Calibrated and saved.",
    "Calibrada y guardada.",
    "Calibrée et enregistrée.",
    "Calibrata e salvata.",
    "Gekalibreerd en opgeslagen.",
];
pub const CAL_TOO_LIGHT: [&str; 6] = [
    "Referenzgewicht zu klein (mindestens 50 g).",
    "Reference weight too small (at least 50 g).",
    "Peso de referencia demasiado pequeño (mínimo 50 g).",
    "Poids de référence trop faible (au moins 50 g).",
    "Peso di riferimento troppo piccolo (almeno 50 g).",
    "Referentiegewicht te klein (minimaal 50 g).",
];
pub const CAL_NO_LOAD: [&str; 6] = [
    "Kaum Last erkannt – liegt das Gewicht wirklich auf dem Teller?",
    "Almost no load detected—is the weight really on the plate?",
    "Apenas se detecta carga: ¿está el peso sobre el plato?",
    "Charge quasi nulle — le poids est-il bien sur le plateau ?",
    "Carico quasi nullo: il peso è davvero sul piatto?",
    "Nauwelijks belasting gemeten – ligt het gewicht wel op het plateau?",
];
pub const CAL_READ_ERR: [&str; 6] = [
    "Waage konnte nicht gelesen werden.",
    "Could not read the scale.",
    "No se pudo leer la báscula.",
    "Impossible de lire la balance.",
    "Impossibile leggere la bilancia.",
    "Kon de weegschaal niet uitlezen.",
];
pub const CAL_FLASH_ERR: [&str; 6] = [
    "Kalibrierung konnte nicht im Flash gespeichert werden.",
    "Could not save calibration to flash.",
    "No se pudo guardar la calibración en la memoria flash.",
    "Impossible d’enregistrer la calibration en mémoire flash.",
    "Impossibile salvare la calibrazione nella memoria flash.",
    "Kon kalibratie niet in flash opslaan.",
];
pub const CAL_OTHER: [&str; 6] = [
    "Kalibrierung fehlgeschlagen ({0}).",
    "Calibration failed ({0}).",
    "Error de calibración ({0}).",
    "Échec de la calibration ({0}).",
    "Calibrazione fallita ({0}).",
    "Kalibratie mislukt ({0}).",
];

// Firmware OTA updates
pub const U_UNAVAIL_MODE: [&str; 6] = [
    "Noch nicht möglich",
    "Not available yet",
    "Aún no disponible",
    "Pas encore disponible",
    "Non ancora disponibile",
    "Nog niet beschikbaar",
];
pub const U_UNAVAIL_NOTE: [&str; 6] = [
    "Diese Station braucht einmal ein Update per USB über die Installationsseite. Danach geht es hier.",
    "This station needs one more USB update via the install page. After that, Wi-Fi updates work here.",
    "Esta estación necesita una actualización por USB desde la página de instalación. Después funcionará aquí.",
    "Cette station a besoin d’une mise à jour par USB via la page d’installation. Ensuite tout se fera ici.",
    "Questa stazione richiede un aggiornamento via USB dalla pagina di installazione. Poi funzionerà da qui.",
    "Dit station heeft eenmalig een USB-update via de installatiepagina nodig. Daarna werkt het hier.",
];
pub const U_MODE_OPEN: [&str; 6] = [
    "Ohne Tastendruck",
    "Without button press",
    "Sin pulsar el botón",
    "Sans appui sur le bouton",
    "Senza premere il pulsante",
    "Zonder knopdruk",
];
pub const U_MODE_BTN: [&str; 6] = [
    "Mit Tastendruck an der Station",
    "Require button press on station",
    "Requiere pulsar el botón en la estación",
    "Bouton requis sur la station",
    "Richiede pressione pulsante sulla stazione",
    "Knopdruk op station vereist",
];
pub const U_TOGGLE_REQ: [&str; 6] = [
    "Tastendruck verlangen",
    "Require button press",
    "Exigir botón",
    "Exiger le bouton",
    "Richiedi pulsante",
    "Knopdruk vereisen",
];
pub const U_TOGGLE_ALLOW: [&str; 6] = [
    "Ohne Tastendruck erlauben",
    "Allow without button",
    "Permitir sin botón",
    "Autoriser sans bouton",
    "Consenti senza pulsante",
    "Zonder knopdruk toestaan",
];
pub const U_RUNNING_NEW: [&str; 6] = [
    "Neue Firmware läuft: {0}. Seite wird neu geladen …",
    "New firmware running: {0}. Reloading page …",
    "Nuevo firmware en marcha: {0}. Recargando página …",
    "Nouveau firmware actif : {0}. Rechargement …",
    "Nuovo firmware attivo: {0}. Ricaricamento …",
    "Nieuwe firmware actief: {0}. Pagina wordt herladen …",
];
pub const U_CHECKING: [&str; 6] = [
    "Suche nach Update …",
    "Checking for update …",
    "Buscando actualización …",
    "Recherche de mise à jour …",
    "Ricerca aggiornamenti …",
    "Zoeken naar updates …",
];
pub const U_UP_TO_DATE: [&str; 6] =
    ["Aktuell ({0})", "Up to date ({0})", "Al día ({0})", "À jour ({0})", "Aggiornato ({0})", "Actueel ({0})"];
pub const U_AVAILABLE: [&str; 6] =
    ["Verfügbar: {0}", "Available: {0}", "Disponible: {0}", "Disponible : {0}", "Disponibile: {0}", "Beschikbaar: {0}"];
pub const U_NONE_NEWER: [&str; 6] = [
    "Keine neuere Version (veröffentlicht: {0})",
    "No newer version (published: {0})",
    "No hay versión más nueva (publicada: {0})",
    "Pas de version plus récente (publiée : {0})",
    "Nessuna versione più recente (pubblicata: {0})",
    "Geen nieuwere versie (gepubliceerd: {0})",
];
pub const U_INSTALL_Q: [&str; 6] = [
    "Firmware {0} herunterladen und installieren?\n\nEinstellungen, Nullpunkt und Kalibrierung bleiben erhalten.",
    "Download and install firmware {0}?\n\nSettings, zero point and calibration will be preserved.",
    "¿Descargar e instalar el firmware {0}?\n\nSe conservarán los ajustes, el cero y la calibración.",
    "Télécharger et installer le firmware {0} ?\n\nLes réglages, le zéro et la calibration seront conservés.",
    "Scaricare e installare il firmware {0}?\n\nImpostazioni, zero e calibrazione resteranno salvati.",
    "Firmware {0} downloaden en installeren?\n\nInstellingen, nulpunt en kalibratie blijven behouden.",
];
pub const U_DOWNLOADING: [&str; 6] = [
    "Firmware wird heruntergeladen …",
    "Downloading firmware …",
    "Descargando firmware …",
    "Téléchargement du firmware …",
    "Download del firmware …",
    "Firmware downloaden …",
];
pub const U_ERR_OFFLINE: [&str; 6] = [
    "Station hat keine Netzwerkverbindung.",
    "Station is offline.",
    "La estación no tiene red.",
    "La station est hors ligne.",
    "La stazione è offline.",
    "Station is offline.",
];
pub const U_ERR_DNS: [&str; 6] = [
    "Update-Server konnte nicht aufgelöst werden (DNS).",
    "Could not resolve update host (DNS).",
    "No se pudo resolver el servidor de actualizaciones (DNS).",
    "Impossible de résoudre le serveur de mise à jour (DNS).",
    "Impossibile risolvere il server di aggiornamento (DNS).",
    "Kan updateserver niet vinden (DNS).",
];
pub const U_ERR_UNREACH: [&str; 6] = [
    "Update-Server nicht erreichbar.",
    "Update server unreachable.",
    "Servidor de actualizaciones inaccesible.",
    "Serveur de mise à jour injoignable.",
    "Server di aggiornamento irraggiungibile.",
    "Updateserver niet bereikbaar.",
];
pub const U_ERR_TLS: [&str; 6] = [
    "HTTPS-Verbindung zum Update-Server fehlgeschlagen.",
    "HTTPS connection to update server failed.",
    "Falló la conexión HTTPS con el servidor de actualizaciones.",
    "Échec de la connexion HTTPS au serveur de mise à jour.",
    "Connessione HTTPS al server di aggiornamento fallita.",
    "HTTPS-verbinding met updateserver mislukt.",
];
pub const U_ERR_NOT_PUB: [&str; 6] = [
    "Noch kein öffentliches Online-Release veröffentlicht.",
    "No public online release published yet.",
    "Aún no hay ninguna versión pública en línea.",
    "Aucune version publique n’est encore publiée en ligne.",
    "Nessuna versione pubblica ancora disponibile online.",
    "Nog geen openbare online release gepubliceerd.",
];
pub const U_ERR_HTTP: [&str; 6] = [
    "Update-Server lieferte einen HTTP-Fehler.",
    "Update server returned an HTTP error.",
    "El servidor de actualizaciones devolvió un error HTTP.",
    "Le serveur de mise à jour a renvoyé une erreur HTTP.",
    "Il server di aggiornamento ha restituito un errore HTTP.",
    "Updateserver gaf een HTTP-fout terug.",
];
pub const U_ERR_MANIFEST: [&str; 6] = [
    "Antwort des Update-Servers konnte nicht gelesen werden.",
    "Could not read update manifest.",
    "No se pudo leer el manifiesto de actualización.",
    "Impossible de lire le manifeste de mise à jour.",
    "Impossibile leggere il manifest di aggiornamento.",
    "Kon updatemanifest niet lezen.",
];
pub const U_OPEN_PENDING: [&str; 6] = [
    "Jetzt die Taste an der Station drücken (LED blinkt blau), um Updates ohne Tastendruck zu erlauben.",
    "Press the button on the station now (LED blinks blue) to allow updates without confirmation.",
    "Pulsa ahora el botón de la estación (LED azul parpadeando) para permitir actualizaciones sin botón.",
    "Appuyez sur le bouton de la station (LED bleue clignotante) pour autoriser les mises à jour sans confirmation.",
    "Premi ora il pulsante sulla stazione (LED blu lampeggiante) per consentire aggiornamenti senza conferma.",
    "Druk nu op de knop op het station (LED knippert blauw) om updates zonder knopdruk toe te staan.",
];
pub const U_RECEIVING: [&str; 6] = [
    "Wird übertragen … {0} %",
    "Uploading … {0} %",
    "Subiendo … {0} %",
    "Envoi … {0} %",
    "Caricamento … {0} %",
    "Uploaden … {0} %",
];
pub const U_CONFIRM_LEFT: [&str; 6] = [
    "Übertragen und geprüft. Jetzt die Taste an der Station drücken (noch {0} s), dann startet die neue Firmware.",
    "Uploaded and verified. Press the button on the station now ({0} s left) to start the new firmware.",
    "Subido y verificado. Pulsa el botón de la estación ahora (quedan {0} s) para iniciar el nuevo firmware.",
    "Envoyé et vérifié. Appuyez sur le bouton de la station ({0} s restantes) pour démarrer le nouveau firmware.",
    "Caricato e verificato. Premi il pulsante sulla stazione ({0} s rimasti) per avviare il nuovo firmware.",
    "Geüpload en gecontroleerd. Druk nu op de knop op het station (nog {0} s) om de nieuwe firmware te starten.",
];
pub const U_RESTARTING: [&str; 6] = [
    "Neue Firmware wird gestartet …",
    "Starting new firmware …",
    "Iniciando nuevo firmware …",
    "Démarrage du nouveau firmware …",
    "Avvio del nuovo firmware …",
    "Nieuwe firmware wordt gestart …",
];
pub const U_PICK_FILE: [&str; 6] = [
    "Bitte zuerst die Datei filagram-app.bin wählen.",
    "Please choose the filagram-app.bin file first.",
    "Elige primero el archivo filagram-app.bin.",
    "Veuillez d’abord choisir le fichier filagram-app.bin.",
    "Scegli prima il file filagram-app.bin.",
    "Kies eerst het bestand filagram-app.bin.",
];
pub const U_UPLOAD_Q: [&str; 6] = [
    "Firmware „{0}“ aufspielen?\n\nEinstellungen, Nullpunkt und Kalibrierung bleiben erhalten.",
    "Upload firmware “{0}”?\n\nSettings, zero point and calibration will be preserved.",
    "¿Subir el firmware «{0}»?\n\nSe conservarán los ajustes, el cero y la calibración.",
    "Installer le firmware « {0} » ?\n\nLes réglages, le zéro et la calibration seront conservés.",
    "Caricare il firmware «{0}»?\n\nImpostazioni, zero e calibrazione resteranno salvati.",
    "Firmware ‘{0}’ uploaden?\n\nInstellingen, nulpunt en kalibratie blijven behouden.",
];
pub const U_UPLOADING: [&str; 6] =
    ["Wird übertragen …", "Uploading …", "Subiendo …", "Envoi …", "Caricamento …", "Uploaden …"];
pub const U_CONFIRM_NOW: [&str; 6] = [
    "Übertragen und geprüft. Jetzt die Taste an der Station drücken, dann startet die neue Firmware.",
    "Uploaded and verified. Press the button on the station now to start the new firmware.",
    "Subido y verificado. Pulsa ahora el botón de la estación para iniciar el nuevo firmware.",
    "Envoyé et vérifié. Appuyez sur le bouton de la station pour démarrer le nouveau firmware.",
    "Caricato e verificato. Premi ora il pulsante sulla stazione per avviare il nuovo firmware.",
    "Geüpload en gecontroleerd. Druk nu op de knop op het station om de nieuwe firmware te starten.",
];
pub const U_STARTING_NOW: [&str; 6] = [
    "Übertragen und geprüft. Neue Firmware wird gestartet …",
    "Uploaded and verified. Starting new firmware …",
    "Subido y verificado. Iniciando nuevo firmware …",
    "Envoyé et vérifié. Démarrage du nouveau firmware …",
    "Caricato e verificato. Avvio del nuovo firmware …",
    "Geüpload en gecontroleerd. Nieuwe firmware wordt gestart …",
];
pub const U_NO_ANSWER: [&str; 6] = [
    "Keine Antwort der Station. Läuft sie neu an, erscheint gleich die neue Version.",
    "No reply from station. If it is restarting, the new version will appear shortly.",
    "Sin respuesta de la estación. Si se está reiniciando, la nueva versión aparecerá enseguida.",
    "Pas de réponse de la station. Si elle redémarre, la nouvelle version apparaîtra bientôt.",
    "Nessuna risposta dalla stazione. Se si sta riavviando, la nuova versione apparirà a breve.",
    "Geen antwoord van het station. Als het herstart, verschijnt de nieuwe versie zo.",
];
pub const U_OPEN_WAIT: [&str; 6] = [
    "Jetzt innerhalb einer Minute die Taste an der Station drücken (LED blinkt blau).",
    "Press the button on the station within one minute (LED blinks blue).",
    "Pulsa el botón de la estación en menos de un minuto (LED azul parpadeando).",
    "Appuyez sur le bouton de la station dans la minute (LED bleue clignotante).",
    "Premi il pulsante sulla stazione entro un minuto (LED blu lampeggiante).",
    "Druk binnen een minuut op de knop op het station (LED knippert blauw).",
];
pub const U_BTN_REQUIRED: [&str; 6] = [
    "Updates brauchen wieder den Tastendruck an der Station.",
    "Updates require the station button again.",
    "Las actualizaciones vuelven a requerir el botón.",
    "Les mises à jour nécessitent à nouveau le bouton.",
    "Gli aggiornamenti richiedono di nuovo il pulsante.",
    "Updates vereisen weer een knopdruk op het station.",
];
pub const U_BTN_NOT_REQUIRED: [&str; 6] = [
    "Updates gehen ohne Tastendruck.",
    "Updates no longer require the button.",
    "Las actualizaciones ya no requieren el botón.",
    "Les mises à jour fonctionnent sans bouton.",
    "Gli aggiornamenti funzionano senza pulsante.",
    "Updates werken zonder knopdruk.",
];
pub const U_ERR_UNAVAIL: [&str; 6] = [
    "Diese Station braucht einmal ein Update per USB über die Installationsseite.",
    "This station needs one USB update via the install page first.",
    "Esta estación necesita primero una actualización por USB desde la página de instalación.",
    "Cette station a d’abord besoin d’une mise à jour par USB via la page d’installation.",
    "Questa stazione richiede prima un aggiornamento via USB dalla pagina di installazione.",
    "Dit station heeft eerst een USB-update via de installatiepagina nodig.",
];
pub const U_ERR_BUSY: [&str; 6] = [
    "Es läuft schon ein Update.",
    "An update is already in progress.",
    "Ya hay una actualización en curso.",
    "Une mise à jour est déjà en cours.",
    "È già in corso un aggiornamento.",
    "Er loopt al een update.",
];
pub const U_ERR_BAD_FILE: [&str; 6] = [
    "Das ist keine Firmware für Filagram. Gebraucht wird filagram-app.bin.",
    "Not a Filagram firmware file. Expected filagram-app.bin.",
    "No es un firmware de Filagram. Se necesita filagram-app.bin.",
    "Ce n’est pas un firmware Filagram. Utilisez filagram-app.bin.",
    "Non è un firmware Filagram. Serve il file filagram-app.bin.",
    "Dit is geen Filagram-firmware. Gebruik filagram-app.bin.",
];
pub const U_ERR_HASH: [&str; 6] = [
    "Datei beschädigt (Prüfsumme stimmt nicht). Nichts geändert.",
    "File corrupted (checksum mismatch). Nothing changed.",
    "Archivo dañado (suma de verificación incorrecta). Sin cambios.",
    "Fichier corrompu (somme de contrôle invalide). Rien n’a changé.",
    "File danneggiato (checksum non valido). Nessuna modifica.",
    "Bestand beschadigd (controlesom klopt niet). Niets gewijzigd.",
];
pub const U_ERR_SIGNATURE: [&str; 6] = [
    "Signatur ungültig: Diese Firmware stammt nicht von Filagram. Update verworfen, nichts geändert.",
    "Invalid signature: this firmware is not from Filagram. Update discarded, nothing changed.",
    "Firma no válida: este firmware no es de Filagram. Actualización descartada, sin cambios.",
    "Signature invalide : ce firmware ne vient pas de Filagram. Mise à jour annulée, rien n’a changé.",
    "Firma non valida: questo firmware non è di Filagram. Aggiornamento annullato, nessuna modifica.",
    "Ongeldige handtekening: deze firmware komt niet van Filagram. Update afgebroken, niets gewijzigd.",
];
pub const U_ERR_OLDER: [&str; 6] = [
    "Die veröffentlichte Version ist älter als die laufende. Zum Zurückgehen filagram-app.bin hochladen.",
    "The published version is older than the running one. To go back, upload filagram-app.bin.",
    "La versión publicada es anterior a la actual. Para volver atrás, sube filagram-app.bin.",
    "La version publiée est plus ancienne que l’actuelle. Pour revenir en arrière, envoyez filagram-app.bin.",
    "La versione pubblicata è più vecchia di quella attuale. Per tornare indietro, carica filagram-app.bin.",
    "De gepubliceerde versie is ouder dan de huidige. Upload filagram-app.bin om terug te gaan.",
];
pub const U_ERR_FLASH: [&str; 6] = [
    "Schreiben in den Flash fehlgeschlagen. Die bisherige Firmware läuft weiter.",
    "Writing to flash failed. The previous firmware remains active.",
    "Error al escribir en flash. Sigue activo el firmware anterior.",
    "Échec d’écriture en mémoire flash. L’ancien firmware reste actif.",
    "Scrittura in flash fallita. Il firmware precedente resta attivo.",
    "Schrijven naar flash mislukt. De vorige firmware blijft actief.",
];
pub const U_ERR_TIMEOUT: [&str; 6] = [
    "Nicht innerhalb einer Minute bestätigt. Update verworfen.",
    "Not confirmed within one minute. Update discarded.",
    "No confirmado en un minuto. Actualización descartada.",
    "Non confirmé dans la minute. Mise à jour annulée.",
    "Non confermato entro un minuto. Aggiornamento annullato.",
    "Niet binnen een minuut bevestigd. Update afgebroken.",
];
pub const U_ERR_LOST: [&str; 6] = [
    "Verbindung abgebrochen. Update verworfen.",
    "Connection lost. Update discarded.",
    "Conexión interrumpida. Actualización descartada.",
    "Connexion interrompue. Mise à jour annulée.",
    "Connessione interrotta. Aggiornamento annullato.",
    "Verbinding verbroken. Update afgebroken.",
];
pub const U_ERR_OTHER: [&str; 6] = [
    "Update fehlgeschlagen ({0}).",
    "Update failed ({0}).",
    "Actualización fallida ({0}).",
    "Échec de la mise à jour ({0}).",
    "Aggiornamento fallito ({0}).",
    "Update mislukt ({0}).",
];
pub const U_ERR_NONE: [&str; 6] = [
    "Update fehlgeschlagen.",
    "Update failed.",
    "Actualización fallida.",
    "Échec de la mise à jour.",
    "Aggiornamento fallito.",
    "Update mislukt.",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_six_languages() {
        assert_eq!(Lang::from_code("de-DE"), Some(Lang::De));
        assert_eq!(Lang::from_code("en-GB"), Some(Lang::En));
        assert_eq!(Lang::from_code("es"), Some(Lang::Es));
        assert_eq!(Lang::from_code("fr_FR"), Some(Lang::Fr));
        assert_eq!(Lang::from_code("it-IT"), Some(Lang::It));
        assert_eq!(Lang::from_code("nl-NL"), Some(Lang::Nl));
        assert_eq!(Lang::from_code("ja"), None);
    }

    #[test]
    fn formats_placeholders() {
        set_lang(Lang::En);
        assert_eq!(fmt1(BADGE_MINUS, "42"), "−42 g since tag");
        set_lang(Lang::De);
        assert_eq!(fmt1(BADGE_MINUS, "42"), "−42 g seit Tag-Stand");
        set_lang(Lang::Nl);
        assert_eq!(fmt3(NOTE_PCT_OF, "81", "1000", ""), "81 % van 1000 g");
    }
}

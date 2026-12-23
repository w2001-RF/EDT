//! Interface texts, in French and Arabic (same wording as the web app's
//! catalogue, `packages/core/src/i18n.ts`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Fr,
    Ar,
}

/// Fixed labels of the window.
pub struct Texts {
    pub window_title: &'static str,
    pub import: &'static str,
    pub export: &'static str,
    pub solve_local: &'static str,
    pub solve_server: &'static str,
    pub solving: &'static str,
    pub standalone: &'static str,
    pub connected: &'static str,
    pub teachers: &'static str,
    pub classes: &'static str,
    pub rooms: &'static str,
    pub last_solve: &'static str,
    pub sync: &'static str,
    pub sync_standalone: &'static str,
    pub sync_connected: &'static str,
    pub replace: &'static str,
    pub dismiss: &'static str,
    pub school: &'static str,
    pub days: [&'static str; 6],
    pub empty: &'static str,
    pub no_version: &'static str,
    pub offline: &'static str,
    pub online: &'static str,
    pub loading: &'static str,
}

const FR: Texts = Texts {
    window_title: "École Plus — Emplois du temps 2026-2027",
    import: "Importer Excel",
    export: "Exporter PDF",
    solve_local: "Résoudre localement",
    solve_server: "Résoudre sur le serveur",
    solving: "Résolution…",
    standalone: "Autonome",
    connected: "Connecté au serveur",
    teachers: "ENSEIGNANTS",
    classes: "CLASSES",
    rooms: "SALLES",
    last_solve: "DERNIÈRE RÉSOLUTION",
    sync: "SYNCHRONISATION",
    sync_standalone: "Mode autonome : les données restent sur ce poste. Passez en mode \
                      connecté pour travailler sur la base du serveur de l'école.",
    sync_connected: "Mode connecté : chaque action est faite sur le serveur de l'école et \
                     visible tout de suite dans l'application web.",
    replace: "Remplacer quand même",
    dismiss: "Fermer",
    school: "École Plus · Kenitra",
    days: ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam"],
    empty: "Aucune donnée : importez le classeur Excel de l'école.",
    no_version: "Aucune version : lancez une résolution.",
    offline: "Hors ligne",
    online: "En ligne",
    loading: "Chargement…",
};

const AR: Texts = Texts {
    // U+202A/U+202C (LRE/PDF, drawn by the Windows title bar) keep the years in order, else they read "2027-2026".
    window_title: "École Plus — استعمالات الزمن \u{202A}2026-2027\u{202C}",
    import: "استيراد Excel",
    export: "تصدير PDF",
    solve_local: "الحل على هذا الجهاز",
    solve_server: "الحل على الخادم",
    solving: "جارٍ الحل…",
    standalone: "مستقل",
    connected: "متصل بالخادم",
    teachers: "الأساتذة",
    classes: "الأقسام",
    rooms: "القاعات",
    last_solve: "آخر حل",
    sync: "المزامنة",
    sync_standalone: "الوضع المستقل: تبقى البيانات على هذا الجهاز. انتقل إلى الوضع المتصل \
                      للعمل على قاعدة بيانات خادم المدرسة.",
    sync_connected: "الوضع المتصل: كل عملية تتم على خادم المدرسة وتظهر فورا في تطبيق الويب.",
    replace: "الاستبدال رغم ذلك",
    dismiss: "إغلاق",
    school: "École Plus · القنيطرة",
    days: ["الإثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"],
    empty: "لا توجد بيانات: استورد ملف Excel الخاص بالمدرسة.",
    no_version: "لا توجد نسخة: أطلق الحل.",
    offline: "غير متصل",
    online: "متصل",
    loading: "جارٍ التحميل…",
};

impl Lang {
    pub fn texts(self) -> &'static Texts {
        match self {
            Lang::Fr => &FR,
            Lang::Ar => &AR,
        }
    }

    pub fn is_rtl(self) -> bool {
        self == Lang::Ar
    }

    pub fn week_title(self, name: &str) -> String {
        match self {
            Lang::Fr => format!("{name} — semaine type"),
            Lang::Ar => format!("{name} — الأسبوع النموذجي"),
        }
    }

    pub fn hours(self, h: u32) -> String {
        match self {
            Lang::Fr => format!("{h} h"),
            Lang::Ar => format!("{h} س"),
        }
    }

    pub fn gaps(self, n: u32) -> String {
        match (self, n) {
            (Lang::Fr, 0) => "aucun trou".into(),
            (Lang::Fr, 1) => "1 trou".into(),
            (Lang::Fr, n) => format!("{n} trous"),
            (Lang::Ar, 0) => "بدون فراغ".into(),
            (Lang::Ar, n) => format!("ساعات الفراغ: {n}"),
        }
    }

    pub fn students(self, n: u16) -> String {
        match self {
            Lang::Fr => format!("{n} élèves"),
            Lang::Ar => format!("{n} تلميذا"),
        }
    }

    pub fn places(self, n: u16) -> String {
        match self {
            Lang::Fr => format!("{n} places"),
            Lang::Ar => format!("{n} مقعدا"),
        }
    }

    pub fn occupied(self, h: u32) -> String {
        match self {
            Lang::Fr => format!("{h} h occupées"),
            Lang::Ar => format!("{h} س مشغولة"),
        }
    }

    pub fn violations(self, n: usize) -> String {
        match (self, n) {
            (Lang::Fr, 0 | 1) => format!("{n} violation"),
            (Lang::Fr, n) => format!("{n} violations"),
            (Lang::Ar, n) => format!("{n} مخالفة"),
        }
    }

    pub fn hard_constraints(self) -> &'static str {
        match self {
            Lang::Fr => "Contraintes dures : ",
            Lang::Ar => "القيود الإلزامية: ",
        }
    }

    pub fn duration(self, ms: u64, cores: Option<usize>) -> String {
        let s = ms.div_ceil(1000);
        let time = if s < 60 {
            match self {
                Lang::Fr => format!("{s} s"),
                Lang::Ar => format!("{s} ث"),
            }
        } else {
            match self {
                Lang::Fr => format!("{} min {} s", s / 60, s % 60),
                Lang::Ar => format!("{} د {} ث", s / 60, s % 60),
            }
        };
        match (self, cores) {
            (Lang::Fr, Some(c)) => format!("Durée : {time} sur {c} cœurs"),
            (Lang::Fr, None) => format!("Durée : {time}"),
            (Lang::Ar, Some(c)) => format!("المدة: {time} على {c} أنوية"),
            (Lang::Ar, None) => format!("المدة: {time}"),
        }
    }

    pub fn version(self, label: &str, local: bool) -> String {
        match (self, local) {
            (Lang::Fr, true) => format!("Version locale : {label}"),
            (Lang::Fr, false) => format!("Version du serveur : {label}"),
            (Lang::Ar, true) => format!("النسخة المحلية: {label}"),
            (Lang::Ar, false) => format!("نسخة الخادم: {label}"),
        }
    }

    pub fn solver_line(self, backend: &str) -> String {
        let name = self.solver_name(backend);
        match self {
            Lang::Fr => format!("Solveur : {name}"),
            Lang::Ar => format!("المحلّل: {name}"),
        }
    }

    pub fn solver_name(self, backend: &str) -> String {
        match (self, backend) {
            (Lang::Fr, "cpsat") => "CP-SAT (embarqué)".into(),
            (Lang::Ar, "cpsat") => "CP-SAT (مدمج)".into(),
            (Lang::Fr, "greedy") => "glouton (embarqué)".into(),
            (Lang::Ar, "greedy") => "جشع (مدمج)".into(),
            (Lang::Fr, "server") => "celui du serveur".into(),
            (Lang::Ar, "server") => "محلّل الخادم".into(),
            (_, other) => other.to_owned(),
        }
    }

    pub fn location(self, standalone: bool, place: &str) -> String {
        match (self, standalone) {
            (Lang::Fr, true) => format!("Base locale : {place}"),
            (Lang::Fr, false) => format!("Serveur : {place}"),
            (Lang::Ar, true) => format!("القاعدة المحلية: {place}"),
            (Lang::Ar, false) => format!("الخادم: {place}"),
        }
    }

    pub fn solved(self, label: &str, placed: usize) -> String {
        match self {
            Lang::Fr => format!("{label} enregistrée : {placed} séances placées."),
            Lang::Ar => format!("تم حفظ {label}: {placed} حصة موضوعة."),
        }
    }

    pub fn imported(self, teachers: usize, lessons: usize) -> String {
        match self {
            Lang::Fr => format!(
                "Import terminé : {teachers} enseignant(s), {lessons} séance(s). Relancez la résolution."
            ),
            Lang::Ar => format!("تم الاستيراد: {teachers} أستاذ، {lessons} حصة. أعد إطلاق الحل."),
        }
    }

    pub fn exported(self, path: &str) -> String {
        match self {
            Lang::Fr => format!("PDF enregistré : {path}"),
            Lang::Ar => format!("تم حفظ PDF: {path}"),
        }
    }

    pub fn offline_error(self, detail: &str) -> String {
        match self {
            Lang::Fr => format!(
                "Serveur injoignable ({detail}). Repassez en mode autonome pour travailler hors ligne."
            ),
            Lang::Ar => {
                format!("تعذر الوصول إلى الخادم ({detail}). عد إلى الوضع المستقل للعمل دون اتصال.")
            }
        }
    }

    pub fn needs_replace(self, detail: &str) -> String {
        match self {
            Lang::Fr => format!("{detail}. L'import supprimerait les versions validées."),
            Lang::Ar => format!("{detail}. سيحذف الاستيراد النسخ المعتمدة."),
        }
    }

    pub fn failed(self, detail: &str) -> String {
        match self {
            Lang::Fr => format!("Échec : {detail}"),
            Lang::Ar => format!("فشل: {detail}"),
        }
    }
}

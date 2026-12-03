// Client-side model helpers shared by web and mobile. Pure functions, no UI.
// Business rules live in Rust; this file only formats and describes data.
import type { DayKind, Slot, Weekday, Schemas } from "@edt/api-client";

export type Lang = "fr" | "ar";
export type SlotGrid = Schemas["SlotGrid"];

export const WEEKDAYS: Weekday[] = ["MON", "TUE", "WED", "THU", "FRI", "SAT"];

const DAY_NAMES: Record<Lang, string[]> = {
  fr: ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi"],
  ar: ["الإثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"],
};

export function dayName(day: Weekday, lang: Lang = "fr"): string {
  return DAY_NAMES[lang][WEEKDAYS.indexOf(day)] ?? day;
}

/** Same grid as the Rust default (`SlotGrid::ecole_plus`), used until the instance is loaded. */
export const DEFAULT_GRID: SlotGrid = {
  slot_starts: [480, 540, 600, 660, 840, 900, 960, 1020],
  slot_minutes: 60,
  afternoon_start: 4,
  closed: (["WED", "SAT"] as Weekday[]).flatMap((day) => [4, 5, 6, 7].map((index) => ({ day, index }))),
};

function hhmm(minutes: number): string {
  return `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;
}

export function slotStart(grid: SlotGrid, index: number): string {
  const m = grid.slot_starts[index];
  return m === undefined ? "" : hhmm(m);
}

export function slotEnd(grid: SlotGrid, index: number, duration = 1): string {
  const m = grid.slot_starts[index + duration - 1];
  return m === undefined ? "" : hhmm(m + grid.slot_minutes);
}

export function isOpen(grid: SlotGrid, slot: Slot): boolean {
  return slot.index < grid.slot_starts.length && !grid.closed.some((c) => c.day === slot.day && c.index === slot.index);
}

export function slotKey(slot: Slot): string {
  return `${slot.day}-${slot.index}`;
}

/** "Lundi · 08:00 – 10:00" */
export function describeSlot(grid: SlotGrid, slot: Slot, duration: number, lang: Lang = "fr"): string {
  return `${dayName(slot.day, lang)} · ${slotStart(grid, slot.index)} – ${slotEnd(grid, slot.index, duration)}`;
}

/** Subject colours from the École Plus mock-ups (background, text). */
const SUBJECT_PALETTE: [string, string][] = [
  ["#E3ECFA", "#1E3A8A"],
  ["#F6E7D3", "#7C2D12"],
  ["#EDE7F6", "#4C1D95"],
  ["#FDF2CC", "#713F12"],
  ["#DDF1EF", "#115E59"],
  ["#E2F2E6", "#14532D"],
  ["#FBE9E7", "#B0040F"],
  ["#F1EDE3", "#57534E"],
  ["#DCEFFC", "#0C4A6E"],
  ["#ECECEC", "#262626"],
];

export function subjectColor(subjectId: number): { background: string; color: string } {
  const [background, color] = SUBJECT_PALETTE[(subjectId - 1) % SUBJECT_PALETTE.length] ?? SUBJECT_PALETTE[0]!;
  return { background, color };
}

/** Annual timeline colours and labels (legend of "Calendrier annuel"). */
export const DAY_KINDS: Record<DayKind, { label: string; background: string; dashed?: boolean }> = {
  teaching: { label: "Cours", background: "#D3DAF4" },
  staggered_start: { label: "Rentrée échelonnée", background: "#F7B9BE" },
  break: { label: "Vacances", background: "#F2C894" },
  public_holiday: { label: "Jour férié", background: "#DA0517" },
  provisional_holiday: { label: "Férié provisoire (date lunaire)", background: "#FFFFFF", dashed: true },
  ramadan_teaching: { label: "Grille Ramadan", background: "#9FC3E6" },
  sunday: { label: "Dimanche", background: "#E7E8EA" },
  exceptional: { label: "Jour exceptionnel", background: "#C9CDD3" },
  outside_year: { label: "Hors année", background: "#F4F4F2" },
};

const MONTHS_FR = ["Janv.", "Févr.", "Mars", "Avr.", "Mai", "Juin", "Juil.", "Août", "Sept.", "Oct.", "Nov.", "Déc."];

export function monthLabel(year: number, month0: number): string {
  return `${MONTHS_FR[month0]} ${year}`;
}

export function formatDuration(ms: number | null | undefined): string {
  if (ms == null) return "—";
  if (ms < 1000) return `${ms} ms`;
  const s = Math.round(ms / 1000);
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60} s`;
}

export function formatHours(minutes: number): string {
  return `${Math.round(minutes / 60)} h`;
}

const WEEKDAYS_SHORT = ["Dim.", "Lun.", "Mar.", "Mer.", "Jeu.", "Ven.", "Sam."];
const MONTHS_SHORT = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];

function parseIso(iso: string): Date {
  return new Date(`${iso}T00:00:00Z`);
}

/** "Lun. 14 sept." (or "Lun. 14 sept. 2026") from an ISO date (`2026-09-14`). */
export function formatDate(iso: string, withYear = false): string {
  const d = parseIso(iso);
  const s = `${WEEKDAYS_SHORT[d.getUTCDay()]} ${d.getUTCDate()} ${MONTHS_SHORT[d.getUTCMonth()]}`;
  return withYear ? `${s} ${d.getUTCFullYear()}` : s;
}

/** Calendar days from `first` to `last`, both included. */
export function daysBetween(first: string, last: string): number {
  return Math.round((parseIso(last).getTime() - parseIso(first).getTime()) / 86_400_000) + 1;
}

/** "2 jours", "14 semaines" (whole weeks only), "1 jour". */
export function formatSpan(first: string, last: string): string {
  const days = daysBetween(first, last);
  if (days >= 14 && days % 7 === 0) return `${days / 7} semaines`;
  return days === 1 ? "1 jour" : `${days} jours`;
}

/** Signed gap in hours: "−12 h", "+3 h", "0 h". */
export function formatGap(minutes: number): string {
  const h = Math.round(minutes / 60);
  return h === 0 ? "0 h" : `${h > 0 ? "−" : "+"}${Math.abs(h)} h`;
}

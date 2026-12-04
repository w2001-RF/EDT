// Readable lines for a version diff ("lignes retirées en rouge, ajoutées en vert").
import type { Instance, SessionAt, TimetableDiff } from "@edt/api-client";
import { DEFAULT_GRID, dayName, messages, slotStart, type Lang } from "@edt/core";

export interface DiffLine {
  key: string;
  kind: "removed" | "added";
  text: string;
}

/** "1AC-A · Arabe · Lundi 08:00 · Salle 101 · Mme Chraibi" */
export function describeSession(instance: Instance, lesson: number, at: SessionAt, lang: Lang = "fr"): string {
  const l = instance.lessons.find((x) => x.id === lesson);
  const cls = instance.classes.find((c) => c.id === l?.class)?.code ?? "?";
  const subject = instance.subjects.find((s) => s.id === l?.subject)?.name ?? "?";
  const room = instance.rooms.find((r) => r.id === at.room)?.name ?? "?";
  const teacher = instance.teachers.find((t) => t.id === at.teacher)?.name ?? `#${at.teacher}`;
  const grid = instance.grid ?? DEFAULT_GRID;
  return `${cls} · ${subject} · ${dayName(at.start.day, lang)} ${slotStart(grid, at.start.index)} · ${room} · ${teacher}`;
}

/** One removed line and one added line per changed session. */
export function diffLines(instance: Instance, diff: TimetableDiff, lang: Lang = "fr"): DiffLine[] {
  return diff.changes.flatMap((c) => {
    const out: DiffLine[] = [];
    if (c.before) out.push({ key: `${c.lesson}-`, kind: "removed", text: describeSession(instance, c.lesson, c.before, lang) });
    if (c.after) out.push({ key: `${c.lesson}+`, kind: "added", text: describeSession(instance, c.lesson, c.after, lang) });
    return out;
  });
}

/** "2 séances déplacées · 15 changements d'enseignant · 120 inchangées" */
export function diffSummary(diff: TimetableDiff, lang: Lang = "fr"): string {
  const m = messages(lang).diff;
  const parts = [m.moved(diff.moved), m.teacherChanged(diff.teacher_changed), m.unchanged(diff.unchanged)];
  if (diff.added) parts.push(m.addedCount(diff.added));
  if (diff.removed) parts.push(m.removedCount(diff.removed));
  return parts.join(" · ");
}

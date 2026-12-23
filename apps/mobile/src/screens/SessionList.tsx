import { StyleSheet, View } from "react-native";
import type { DaySessionRow } from "@edt/viewmodels";
import { colors } from "../theme";
import { Row, T, useRtl } from "../ui";

const NOTE_COLORS: Record<DaySessionRow["tone"], { bg: string; fg: string }> = {
  normal: { bg: "transparent", fg: colors.muted },
  cover: { bg: colors.info, fg: colors.navy },
  pending: { bg: colors.pending, fg: colors.pendingText },
  absent: { bg: colors.soft, fg: colors.muted },
};

/** Chronological list of sessions, one card per session. */
export function SessionList({ rows, empty }: { rows: DaySessionRow[]; empty: string }) {
  const rtl = useRtl();
  if (rows.length === 0) return <T style={styles.empty}>{empty}</T>;
  return (
    <View>
      {rows.map((r) => (
        <Row key={r.key} style={[styles.row, r.tone === "absent" && { opacity: 0.6 }]}>
          <View style={styles.time}>
            <T style={styles.timeText}>{r.time.split(" – ")[0]}</T>
            <T style={styles.timeEnd}>{r.time.split(" – ")[1]}</T>
          </View>
          <View
            style={[
              styles.body,
              { backgroundColor: r.color.background },
              rtl ? { borderRightWidth: 4, borderRightColor: r.color.color } : { borderLeftWidth: 4, borderLeftColor: r.color.color },
            ]}
          >
            <T style={[styles.subject, { color: r.color.color }]}>{r.subject}</T>
            <T style={styles.place}>{r.place}</T>
            {r.note ? (
              <View style={[styles.note, { backgroundColor: NOTE_COLORS[r.tone].bg, alignSelf: rtl ? "flex-end" : "flex-start" }]}>
                <T style={[styles.noteText, { color: NOTE_COLORS[r.tone].fg }]}>{r.note}</T>
              </View>
            ) : null}
          </View>
        </Row>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  empty: { color: colors.muted, paddingVertical: 8 },
  row: { alignItems: "stretch", marginBottom: 10 },
  time: { width: 58, paddingTop: 10 },
  timeText: { fontWeight: "700", fontSize: 15 },
  timeEnd: { color: colors.muted, fontSize: 13 },
  body: { flex: 1, borderRadius: 12, padding: 12 },
  subject: { fontWeight: "700", fontSize: 16 },
  place: { color: colors.text, marginTop: 2 },
  note: { marginTop: 8, borderRadius: 8, paddingHorizontal: 8, paddingVertical: 3 },
  noteText: { fontSize: 13, fontWeight: "600" },
});

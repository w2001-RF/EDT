// "Semaine": Monday to Saturday, with covers and days without classes.
import { observer } from "mobx-react-lite";
import { RefreshControl, ScrollView, StyleSheet } from "react-native";
import type { AppStore } from "../store";
import { colors } from "../theme";
import { Banner, Card, Row, T } from "../ui";
import { SessionList } from "./SessionList";

export const WeekScreen = observer(function WeekScreen({ store }: { store: AppStore }) {
  const vm = store.teacher;
  const m = store.m;
  if (!vm) return <Banner text={m.chooseFirst} tone="info" />;
  return (
    <ScrollView
      contentContainerStyle={styles.page}
      refreshControl={<RefreshControl refreshing={vm.loading} onRefresh={store.refresh} />}
    >
      {vm.error ? <Banner text={m.unreachable(vm.error)} tone="error" /> : null}
      {vm.week ? (
        <Row style={styles.load}>
          <T style={{ fontWeight: "700" }}>{m.weekLoad}</T>
          <T style={styles.loadValue}>{vm.weekLoad}</T>
        </Row>
      ) : null}
      {vm.days.map((d) => (
        <Card key={d.date} style={d.isToday ? { borderColor: colors.navy, borderWidth: 2 } : undefined}>
          <T style={styles.day}>{d.title}</T>
          {d.off ? <T style={styles.off}>{m.noClasses(d.off)}</T> : <SessionList rows={d.rows} empty={m.noSession} />}
        </Card>
      ))}
    </ScrollView>
  );
});

const styles = StyleSheet.create({
  page: { padding: 18, paddingBottom: 40 },
  load: { justifyContent: "space-between", marginBottom: 14 },
  loadValue: { fontWeight: "800", color: colors.navy, fontSize: 17 },
  day: { fontWeight: "800", fontSize: 16, color: colors.navy, marginBottom: 10 },
  off: { color: colors.muted },
});

// "Ma journée": greeting, the proposed cover, today's sessions, week load.
import { observer } from "mobx-react-lite";
import { Image, Pressable, RefreshControl, ScrollView, StyleSheet, View } from "react-native";
import type { AppStore } from "../store";
import { colors, radius } from "../theme";
import { Banner, Button, Card, Row, SectionTitle, T } from "../ui";
import { SessionList } from "./SessionList";

export const TodayScreen = observer(function TodayScreen({ store }: { store: AppStore }) {
  const vm = store.teacher;
  const m = store.m;
  if (!vm) return <Banner text={m.chooseFirst} tone="info" />;
  const card = vm.proposalCard;
  const today = vm.today;
  return (
    <ScrollView
      contentContainerStyle={styles.page}
      refreshControl={<RefreshControl refreshing={vm.loading} onRefresh={store.refresh} />}
    >
      <Row style={styles.header}>
        <Image source={require("../../assets/logo-ecole-plus.png")} style={styles.logo} accessibilityIgnoresInvertColors />
        <View style={{ flex: 1, marginHorizontal: 12 }}>
          <T style={styles.hello}>{vm.greeting}</T>
          <T style={styles.date}>{vm.dateTitle}</T>
        </View>
      </Row>
      {vm.error ? (
        <View>
          <Banner text={m.unreachable(vm.error)} tone="error" />
          <Button label={m.retry} kind="secondary" onPress={store.refresh} />
        </View>
      ) : null}
      {today ? <T style={styles.count}>{vm.sessionCount}</T> : null}

      {card ? (
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={`${card.kicker}. ${card.what}. ${card.when}`}
          onPress={() => store.openProposal(card.key)}
          style={({ pressed }) => [styles.proposal, pressed && { opacity: 0.9 }]}
        >
          <T style={styles.kicker}>{card.kicker.toUpperCase()}</T>
          <T style={styles.what}>{card.what}</T>
          <T style={styles.light}>{card.when}</T>
          <T style={styles.light}>
            {card.room} · {card.replacing}
          </T>
          {card.more ? <T style={styles.more}>{card.more}</T> : null}
          <View style={styles.openPill}>
            <T style={styles.openText}>{m.open}</T>
          </View>
        </Pressable>
      ) : null}

      {today ? (
        <>
          <SectionTitle>{m.todaySessions}</SectionTitle>
          {today.off ? <Banner text={m.noClasses(today.off)} tone="info" /> : <SessionList rows={today.rows} empty={m.noSession} />}
        </>
      ) : null}

      {vm.week ? (
        <Card style={{ marginTop: 8 }}>
          <Row style={{ justifyContent: "space-between" }}>
            <T style={styles.loadTitle}>{m.weekLoad}</T>
            <T style={styles.loadValue}>{vm.weekLoad}</T>
          </Row>
          <View style={styles.bar}>
            <View style={[styles.barFill, { width: `${Math.round(vm.weekRatio * 100)}%` }, store.rtl && { alignSelf: "flex-end" }]} />
          </View>
        </Card>
      ) : null}
    </ScrollView>
  );
});

const styles = StyleSheet.create({
  page: { padding: 18, paddingBottom: 40 },
  header: { marginBottom: 12 },
  logo: { width: 52, height: 62, resizeMode: "contain" },
  hello: { fontSize: 22, fontWeight: "800", color: colors.navy },
  date: { color: colors.muted, marginTop: 2 },
  count: { fontSize: 15, fontWeight: "600", marginBottom: 14 },
  proposal: { backgroundColor: colors.navy, borderRadius: radius, padding: 18, marginBottom: 18 },
  kicker: { color: "#c9d2ff", fontSize: 12, fontWeight: "800", letterSpacing: 1, marginBottom: 6 },
  what: { color: "#fff", fontSize: 19, fontWeight: "800", marginBottom: 4 },
  light: { color: "#e6e9ff", marginTop: 2 },
  more: { color: "#c9d2ff", marginTop: 8, fontSize: 13 },
  openPill: { marginTop: 14, backgroundColor: "#fff", borderRadius: 10, paddingVertical: 10, alignItems: "center" },
  openText: { color: colors.navy, fontWeight: "700", textAlign: "center" },
  loadTitle: { fontWeight: "700" },
  loadValue: { fontWeight: "800", color: colors.navy, fontSize: 17 },
  bar: { height: 8, backgroundColor: colors.soft, borderRadius: 4, marginTop: 10, overflow: "hidden" },
  barFill: { height: 8, backgroundColor: colors.navy, borderRadius: 4 },
});

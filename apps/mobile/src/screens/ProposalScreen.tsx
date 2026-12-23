// "Remplacement proposé": the session, why this teacher, the absent
// teacher's instructions, then "Accepter" or "Je ne peux pas".
import { observer } from "mobx-react-lite";
import { Pressable, ScrollView, StyleSheet, View } from "react-native";
import type { AppStore } from "../store";
import { colors } from "../theme";
import { Banner, Button, Card, Row, SectionTitle, T, useRtl } from "../ui";

export const ProposalScreen = observer(function ProposalScreen({ store }: { store: AppStore }) {
  const vm = store.proposal;
  const rtl = useRtl();
  if (!vm) return null;
  const m = store.m;
  const outcome = vm.outcome;
  return (
    <ScrollView contentContainerStyle={styles.page}>
      <Pressable accessibilityRole="button" onPress={store.closeProposal} style={styles.back} hitSlop={12}>
        <T style={styles.backText}>{rtl ? `${m.back} ›` : `‹ ${m.back}`}</T>
      </Pressable>
      <T style={styles.kicker}>{m.proposalKicker.toUpperCase()}</T>

      <Card>
        <T style={styles.label}>{m.session}</T>
        <T style={styles.title}>{vm.title}</T>
        <T style={styles.line}>{vm.when}</T>
        <T style={styles.line}>{vm.room}</T>
        <T style={[styles.line, { color: colors.muted }]}>{vm.replacing}</T>
      </Card>

      <SectionTitle>{m.why}</SectionTitle>
      <Card>
        {vm.reasons.map((r) => (
          <Row key={r} style={styles.reason}>
            <View style={styles.check}>
              <T style={styles.checkMark}>✓</T>
            </View>
            <T style={{ flex: 1 }}>{r}</T>
          </Row>
        ))}
      </Card>

      <SectionTitle>{m.instructions}</SectionTitle>
      <Card>
        <T>{vm.instructions}</T>
      </Card>

      {vm.error ? <Banner text={vm.error} tone="error" /> : null}
      {outcome ? (
        <>
          <Banner text={outcome.text} tone={outcome.tone} />
          <Button label={m.back} kind="secondary" onPress={store.closeProposal} />
        </>
      ) : (
        <>
          <Button label={m.accept} onPress={vm.accept} busy={vm.state === "sending"} />
          <Button label={m.decline} kind="secondary" onPress={vm.decline} disabled={vm.state === "sending"} />
        </>
      )}
    </ScrollView>
  );
});

const styles = StyleSheet.create({
  page: { padding: 18, paddingBottom: 40 },
  back: { paddingVertical: 6, marginBottom: 8 },
  backText: { color: colors.navy, fontWeight: "700", fontSize: 16 },
  kicker: { color: colors.red, fontWeight: "800", letterSpacing: 1, fontSize: 12, marginBottom: 10 },
  label: { color: colors.muted, fontSize: 13, fontWeight: "600", marginBottom: 4 },
  title: { fontSize: 20, fontWeight: "800", color: colors.navy, marginBottom: 6 },
  line: { marginTop: 2 },
  reason: { alignItems: "flex-start", marginBottom: 10 },
  check: {
    width: 22,
    height: 22,
    borderRadius: 11,
    backgroundColor: colors.goodBg,
    alignItems: "center",
    justifyContent: "center",
    marginHorizontal: 10,
  },
  checkMark: { color: colors.good, fontWeight: "900", fontSize: 13, textAlign: "center" },
});

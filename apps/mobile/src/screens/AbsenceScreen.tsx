// "Absence": the teacher declares an absence and leaves instructions.
import { observer } from "mobx-react-lite";
import { KeyboardAvoidingView, Platform, ScrollView, StyleSheet } from "react-native";
import type { AppStore } from "../store";
import { colors } from "../theme";
import { Banner, Button, Field, T } from "../ui";

export const AbsenceScreen = observer(function AbsenceScreen({ store }: { store: AppStore }) {
  const vm = store.absence;
  const m = store.m;
  if (!vm) return <Banner text={m.chooseFirst} tone="info" />;
  return (
    <KeyboardAvoidingView style={{ flex: 1 }} behavior={Platform.OS === "ios" ? "padding" : undefined}>
      <ScrollView contentContainerStyle={styles.page} keyboardShouldPersistTaps="handled">
        <T style={styles.title}>{m.absenceTitle}</T>
        <Field label={m.absenceFrom} value={vm.first} onChange={(v) => vm.set("first", v)} keyboard="numbers-and-punctuation" ltr />
        <Field label={m.absenceTo} value={vm.last} onChange={(v) => vm.set("last", v)} keyboard="numbers-and-punctuation" ltr />
        <Field label={m.absenceReason} value={vm.reason} onChange={(v) => vm.set("reason", v)} />
        <Field
          label={m.absenceInstructions}
          value={vm.instructions}
          onChange={(v) => vm.set("instructions", v)}
          placeholder={m.absenceInstructionsHint}
          multiline
        />
        {vm.error ? <Banner text={vm.error} tone="error" /> : null}
        {vm.notice ? <Banner text={vm.notice} tone="ok" /> : null}
        <Button label={m.absenceSubmit} onPress={() => void vm.submit()} disabled={!vm.canSend} busy={vm.sending} />
      </ScrollView>
    </KeyboardAvoidingView>
  );
});

const styles = StyleSheet.create({
  page: { padding: 18, paddingBottom: 40 },
  title: { fontSize: 20, fontWeight: "800", color: colors.navy, marginBottom: 16 },
});

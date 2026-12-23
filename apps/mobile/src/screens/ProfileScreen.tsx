// "Profil": server address, own name, language and a trial date.
import { observer } from "mobx-react-lite";
import { useEffect, useState } from "react";
import { ScrollView, StyleSheet, View } from "react-native";
import type { AppStore } from "../store";
import { colors } from "../theme";
import { Banner, Button, Choice, Field, Row, SectionTitle, T } from "../ui";

export const ProfileScreen = observer(function ProfileScreen({ store }: { store: AppStore }) {
  const vm = store.profile;
  const m = vm.m;
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    void vm.loadTeachers();
  }, [vm]);
  const save = async () => {
    await store.save(vm.settings);
    setSaved(true);
  };
  return (
    <ScrollView contentContainerStyle={styles.page} keyboardShouldPersistTaps="handled">
      <T style={styles.title}>{m.profileTitle}</T>
      <Banner text={m.noSignIn} tone="info" />

      <Field
        label={m.server}
        value={vm.draft.serverUrl}
        onChange={(v) => {
          vm.set("serverUrl", v);
          setSaved(false);
        }}
        keyboard="url"
        ltr
      />
      <Button label={m.loadTeachers} kind="secondary" onPress={() => void vm.loadTeachers()} busy={vm.loading} />
      {vm.error ? (
        <View style={{ marginTop: 12 }}>
          <Banner text={vm.error} tone="error" />
        </View>
      ) : null}

      <SectionTitle>{m.iAm}</SectionTitle>
      {vm.teachers.map((t) => (
        <Choice
          key={t.id}
          label={t.name}
          selected={vm.draft.teacher === t.id}
          onPress={() => {
            vm.set("teacher", t.id);
            setSaved(false);
          }}
        />
      ))}

      <SectionTitle>{m.language}</SectionTitle>
      <Row style={{ gap: 8 }}>
        <Choice label="Français" selected={vm.draft.lang === "fr"} onPress={() => vm.set("lang", "fr")} />
        <Choice label="العربية" selected={vm.draft.lang === "ar"} onPress={() => vm.set("lang", "ar")} />
      </Row>

      <View style={{ marginTop: 14 }}>
        <Field label={m.date} value={vm.draft.date} onChange={(v) => vm.set("date", v)} placeholder={m.dateHint} keyboard="numbers-and-punctuation" ltr />
      </View>
      {!vm.dateValid ? <Banner text={m.badDate} tone="error" /> : null}
      {saved ? <Banner text={m.saved} tone="ok" /> : null}
      <Button label={m.save} onPress={() => void save()} disabled={vm.draft.teacher == null || !vm.dateValid} />
    </ScrollView>
  );
});

const styles = StyleSheet.create({
  page: { padding: 18, paddingBottom: 40 },
  title: { fontSize: 20, fontWeight: "800", color: colors.navy, marginBottom: 14 },
});

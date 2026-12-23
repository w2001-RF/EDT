// Root of the teachers' app: tabs "Aujourd'hui", "Semaine", "Absence",
// "Profil"; "Remplacement proposé" opens over "Aujourd'hui".
import { StatusBar } from "expo-status-bar";
import { observer } from "mobx-react-lite";
import { useEffect, useState } from "react";
import { ActivityIndicator, AppState, Pressable, StyleSheet, Text, View } from "react-native";
import { SafeAreaProvider, SafeAreaView } from "react-native-safe-area-context";
import { onNotificationTap } from "./notifications";
import { AbsenceScreen } from "./screens/AbsenceScreen";
import { ProfileScreen } from "./screens/ProfileScreen";
import { ProposalScreen } from "./screens/ProposalScreen";
import { TodayScreen } from "./screens/TodayScreen";
import { WeekScreen } from "./screens/WeekScreen";
import { AppStore, POLL_MS, type Tab } from "./store";
import { colors } from "./theme";
import { RtlContext } from "./ui";

const TABS: { tab: Tab; icon: string }[] = [
  { tab: "today", icon: "●" },
  { tab: "week", icon: "▦" },
  { tab: "absence", icon: "✎" },
  { tab: "profile", icon: "◉" },
];

const Screen = observer(function Screen({ store }: { store: AppStore }) {
  if (store.proposal) return <ProposalScreen store={store} />;
  switch (store.tab) {
    case "today":
      return <TodayScreen store={store} />;
    case "week":
      return <WeekScreen store={store} />;
    case "absence":
      return <AbsenceScreen store={store} />;
    case "profile":
      return <ProfileScreen store={store} />;
  }
});

const TabBar = observer(function TabBar({ store }: { store: AppStore }) {
  const tabs = store.rtl ? [...TABS].reverse() : TABS;
  return (
    <View style={styles.tabs} accessibilityRole="tablist">
      {tabs.map(({ tab, icon }) => {
        const on = store.tab === tab;
        return (
          <Pressable
            key={tab}
            accessibilityRole="tab"
            accessibilityState={{ selected: on }}
            onPress={() => store.setTab(tab)}
            style={styles.tab}
          >
            <Text style={[styles.tabIcon, on && { color: colors.navy }]}>{icon}</Text>
            <Text style={[styles.tabLabel, on && { color: colors.navy, fontWeight: "700" }]}>{store.m.tabs[tab]}</Text>
          </Pressable>
        );
      })}
    </View>
  );
});

const Root = observer(function Root({ store }: { store: AppStore }) {
  if (!store.ready) {
    return (
      <View style={styles.loading}>
        <ActivityIndicator color={colors.navy} size="large" />
      </View>
    );
  }
  return (
    <RtlContext.Provider value={store.rtl}>
      <SafeAreaView style={styles.app} edges={["top", "left", "right"]}>
        <View style={{ flex: 1 }}>
          <Screen store={store} />
        </View>
        <SafeAreaView edges={["bottom"]} style={{ backgroundColor: colors.card }}>
          <TabBar store={store} />
        </SafeAreaView>
      </SafeAreaView>
    </RtlContext.Provider>
  );
});

export default function App() {
  const [store] = useState(() => new AppStore());
  useEffect(() => {
    void store.start();
    // New proposals: checked every minute while the app is open, and when
    // it comes back to the foreground.
    const timer = setInterval(() => void store.refresh(), POLL_MS);
    const foreground = AppState.addEventListener("change", (state) => {
      if (state === "active") void store.refresh();
    });
    const tap = onNotificationTap((key) => {
      void store.refresh().then(() => store.openProposal(key));
    });
    return () => {
      clearInterval(timer);
      foreground.remove();
      tap();
    };
  }, [store]);
  return (
    <SafeAreaProvider>
      <StatusBar style="dark" />
      <Root store={store} />
    </SafeAreaProvider>
  );
}

const styles = StyleSheet.create({
  app: { flex: 1, backgroundColor: colors.bg },
  loading: { flex: 1, alignItems: "center", justifyContent: "center", backgroundColor: colors.bg },
  tabs: {
    flexDirection: "row",
    borderTopWidth: 1,
    borderTopColor: colors.border,
    backgroundColor: colors.card,
    paddingTop: 6,
    paddingBottom: 6,
  },
  tab: { flex: 1, alignItems: "center", paddingVertical: 4 },
  tabIcon: { fontSize: 18, color: colors.muted },
  tabLabel: { fontSize: 12, color: colors.muted, marginTop: 2 },
});

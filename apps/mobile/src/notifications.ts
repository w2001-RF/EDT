// Local notifications for new cover proposals. The app checks the server
// while it is open (and when it comes back to the foreground); no push
// service is involved, so nothing leaves the school's network.
import * as Notifications from "expo-notifications";
import { Platform } from "react-native";

const supported = Platform.OS === "android" || Platform.OS === "ios";

if (supported) {
  Notifications.setNotificationHandler({
    handleNotification: async () => ({
      shouldShowBanner: true,
      shouldShowList: true,
      shouldPlaySound: true,
      shouldSetBadge: false,
    }),
  });
}

/** Asks once; false when refused or not available (web). */
export async function allowNotifications(): Promise<boolean> {
  if (!supported) return false;
  if (Platform.OS === "android") {
    await Notifications.setNotificationChannelAsync("proposals", {
      name: "Remplacements proposés",
      importance: Notifications.AndroidImportance.HIGH,
    });
  }
  const current = await Notifications.getPermissionsAsync();
  if (current.granted) return true;
  const asked = await Notifications.requestPermissionsAsync();
  return asked.granted;
}

/** Shows a notification now; `key` is passed back when it is tapped. */
export async function notify(title: string, body: string, key: string): Promise<void> {
  if (!supported) return;
  await Notifications.scheduleNotificationAsync({
    content: { title, body, data: { proposal: key } },
    trigger: Platform.OS === "android" ? { channelId: "proposals" } : null,
  });
}

/** Calls `open` with the proposal key of a tapped notification. */
export function onNotificationTap(open: (key: string) => void): () => void {
  if (!supported) return () => {};
  const sub = Notifications.addNotificationResponseReceivedListener((response) => {
    const key = response.notification.request.content.data?.proposal;
    if (typeof key === "string") open(key);
  });
  return () => sub.remove();
}

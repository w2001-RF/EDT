// Small building blocks of the screens. Arabic mirrors the layout: rows
// run right to left and text is right-aligned (without restarting the app,
// which I18nManager.forceRTL would need).
import { createContext, useContext, type ReactNode } from "react";
import {
  ActivityIndicator,
  Pressable,
  StyleSheet,
  Text,
  TextInput,
  View,
  type StyleProp,
  type TextStyle,
  type ViewStyle,
} from "react-native";
import { colors, radius } from "./theme";

export const RtlContext = createContext(false);

export function useRtl(): boolean {
  return useContext(RtlContext);
}

export function Row({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  const rtl = useRtl();
  return <View style={[{ flexDirection: rtl ? "row-reverse" : "row", alignItems: "center" }, style]}>{children}</View>;
}

export function T({
  children,
  style,
  numberOfLines,
}: {
  children: ReactNode;
  style?: StyleProp<TextStyle>;
  numberOfLines?: number;
}) {
  const rtl = useRtl();
  return (
    <Text
      numberOfLines={numberOfLines}
      style={[styles.text, { textAlign: rtl ? "right" : "left", writingDirection: rtl ? "rtl" : "ltr" }, style]}
    >
      {children}
    </Text>
  );
}

export function Card({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  return <View style={[styles.card, style]}>{children}</View>;
}

export function SectionTitle({ children }: { children: ReactNode }) {
  return <T style={styles.section}>{children}</T>;
}

export function Button({
  label,
  onPress,
  kind = "primary",
  disabled,
  busy,
}: {
  label: string;
  onPress: () => void;
  kind?: "primary" | "secondary" | "light";
  disabled?: boolean;
  busy?: boolean;
}) {
  const look = kind === "primary" ? styles.primary : kind === "light" ? styles.light : styles.secondary;
  const text = kind === "primary" ? "#fff" : colors.navy;
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityState={{ disabled: !!disabled, busy: !!busy }}
      onPress={onPress}
      disabled={disabled || busy}
      style={({ pressed }) => [styles.button, look, (disabled || busy) && { opacity: 0.5 }, pressed && { opacity: 0.8 }]}
    >
      {busy ? <ActivityIndicator color={text} /> : <Text style={[styles.buttonText, { color: text }]}>{label}</Text>}
    </Pressable>
  );
}

export function Field({
  label,
  value,
  onChange,
  placeholder,
  multiline,
  keyboard,
  ltr,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  multiline?: boolean;
  keyboard?: "default" | "url" | "numbers-and-punctuation";
  /** Dates and addresses stay left to right in Arabic too. */
  ltr?: boolean;
}) {
  const rtl = useRtl() && !ltr;
  return (
    <View style={{ marginBottom: 14 }}>
      <T style={styles.label}>{label}</T>
      <TextInput
        accessibilityLabel={label}
        value={value}
        onChangeText={onChange}
        placeholder={placeholder}
        placeholderTextColor={colors.muted}
        multiline={multiline}
        keyboardType={keyboard ?? "default"}
        autoCapitalize={keyboard === "url" ? "none" : "sentences"}
        autoCorrect={!keyboard || keyboard === "default"}
        style={[styles.input, multiline && { minHeight: 90, textAlignVertical: "top" }, { textAlign: rtl ? "right" : "left" }]}
      />
    </View>
  );
}

export function Banner({ text, tone }: { text: string; tone: "ok" | "info" | "error" }) {
  const look =
    tone === "ok"
      ? { backgroundColor: colors.goodBg, color: colors.good }
      : tone === "error"
        ? { backgroundColor: colors.badBg, color: colors.bad }
        : { backgroundColor: colors.info, color: colors.navy };
  return (
    <View accessibilityRole="alert" style={[styles.banner, { backgroundColor: look.backgroundColor }]}>
      <T style={{ color: look.color, fontWeight: "600" }}>{text}</T>
    </View>
  );
}

export function Choice({ label, selected, onPress }: { label: string; selected: boolean; onPress: () => void }) {
  return (
    <Pressable
      accessibilityRole="radio"
      accessibilityState={{ selected }}
      onPress={onPress}
      style={[styles.choice, selected && styles.choiceOn]}
    >
      <Text style={[styles.choiceText, selected && { color: "#fff" }]}>{label}</Text>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  text: { color: colors.text, fontSize: 15 },
  card: {
    backgroundColor: colors.card,
    borderRadius: radius,
    borderWidth: 1,
    borderColor: colors.border,
    padding: 16,
    marginBottom: 14,
  },
  section: { fontSize: 13, fontWeight: "700", color: colors.muted, marginBottom: 8, marginTop: 6, letterSpacing: 0.3 },
  button: { borderRadius: 12, paddingVertical: 14, paddingHorizontal: 18, alignItems: "center", marginTop: 10 },
  primary: { backgroundColor: colors.navy },
  secondary: { backgroundColor: colors.card, borderWidth: 1, borderColor: colors.navy },
  light: { backgroundColor: "#fff" },
  buttonText: { fontSize: 16, fontWeight: "700" },
  label: { fontSize: 13, fontWeight: "600", color: colors.muted, marginBottom: 6 },
  input: {
    backgroundColor: colors.card,
    borderWidth: 1,
    borderColor: colors.border,
    borderRadius: 10,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontSize: 16,
    color: colors.text,
  },
  banner: { borderRadius: 12, padding: 12, marginBottom: 14 },
  choice: {
    borderWidth: 1,
    borderColor: colors.border,
    borderRadius: 10,
    paddingVertical: 10,
    paddingHorizontal: 14,
    marginBottom: 8,
    backgroundColor: colors.card,
  },
  choiceOn: { backgroundColor: colors.navy, borderColor: colors.navy },
  choiceText: { fontSize: 15, color: colors.text },
});

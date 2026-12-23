// Glue of the app: settings kept on the phone, the ViewModels of the open
// screens, the current tab, and the check for new proposals. Screen logic
// lives in @edt/viewmodels (shared with the web, tested there).
import AsyncStorage from "@react-native-async-storage/async-storage";
import { makeAutoObservable, runInAction } from "mobx";
import { createApiClient, type ApiClient } from "@edt/api-client";
import { messages } from "@edt/core";
import {
  AbsenceRequestViewModel,
  DEFAULT_SETTINGS,
  ProfileViewModel,
  ProposalViewModel,
  TeacherViewModel,
  newProposals,
  proposalKey,
  todayIso,
  type MobileSettings,
} from "@edt/viewmodels";
import { allowNotifications, notify } from "./notifications";

export type Tab = "today" | "week" | "absence" | "profile";

const SETTINGS_KEY = "edt.settings";
const SEEN_KEY = "edt.seenProposals";
/** How often the open app asks the server for new proposals. */
export const POLL_MS = 60_000;

export class AppStore {
  settings: MobileSettings = DEFAULT_SETTINGS;
  ready = false;
  tab: Tab = "today";
  teacher: TeacherViewModel | null = null;
  proposal: ProposalViewModel | null = null;
  absence: AbsenceRequestViewModel | null = null;
  profile: ProfileViewModel;
  /** Proposals already notified, so each one is announced once. */
  private seen = new Set<string>();
  private client: ApiClient;

  constructor() {
    this.client = createApiClient(this.settings.serverUrl);
    this.profile = new ProfileViewModel(this.settings, (url) => createApiClient(url));
    makeAutoObservable<AppStore, "client" | "seen">(this, { client: false, seen: false }, { autoBind: true });
  }

  get m() {
    return messages(this.settings.lang).mobile;
  }

  get rtl(): boolean {
    return messages(this.settings.lang).dir === "rtl";
  }

  /** Day shown: the trial date of the profile, else today. */
  get date(): string {
    return this.settings.date || todayIso();
  }

  async start(): Promise<void> {
    try {
      const raw = await AsyncStorage.getItem(SETTINGS_KEY);
      const seen = await AsyncStorage.getItem(SEEN_KEY);
      runInAction(() => {
        if (raw) this.settings = { ...DEFAULT_SETTINGS, ...(JSON.parse(raw) as Partial<MobileSettings>) };
        if (seen) this.seen = new Set(JSON.parse(seen) as string[]);
      });
    } catch {
      // Unreadable settings: start from the defaults.
    }
    this.apply();
    runInAction(() => {
      this.ready = true;
      if (this.settings.teacher == null) this.tab = "profile";
    });
    void allowNotifications();
    await this.refresh();
  }

  /** Rebuilds the ViewModels after a change of server, teacher, language or date. */
  private apply(): void {
    const s = this.settings;
    this.client = createApiClient(s.serverUrl);
    this.profile = new ProfileViewModel(s, (url) => createApiClient(url));
    this.proposal = null;
    if (s.teacher == null) {
      this.teacher = null;
      this.absence = null;
      return;
    }
    this.teacher = new TeacherViewModel(this.client, s.teacher, this.date);
    this.teacher.setLang(s.lang);
    this.absence = new AbsenceRequestViewModel(this.client, s.teacher, this.date);
    this.absence.setLang(s.lang);
  }

  async save(settings: MobileSettings): Promise<void> {
    this.settings = settings;
    await AsyncStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
    this.apply();
    if (settings.teacher != null) this.tab = "today";
    await this.refresh();
  }

  setTab(tab: Tab): void {
    this.tab = tab;
    this.proposal = null;
    if (tab === "today" || tab === "week") void this.refresh();
  }

  /** Reloads the day and notifies proposals not announced yet. */
  async refresh(): Promise<void> {
    const vm = this.teacher;
    if (!vm) return;
    await vm.load();
    const fresh = newProposals(this.seen, vm.proposals);
    if (fresh.length === 0) return;
    for (const p of fresh) {
      const n = vm.notification(p);
      await notify(n.title, n.body, proposalKey(p));
      this.seen.add(proposalKey(p));
    }
    await AsyncStorage.setItem(SEEN_KEY, JSON.stringify([...this.seen].slice(-200)));
  }

  /** Opens "Remplacement proposé" (from the card or a notification). */
  openProposal(key: string): void {
    const vm = this.teacher;
    const p = vm?.proposal(key);
    if (!vm || !p || this.settings.teacher == null) return;
    const proposal = new ProposalViewModel(this.client, this.settings.teacher, p, vm.instance);
    proposal.setLang(this.settings.lang);
    this.tab = "today";
    this.proposal = proposal;
  }

  /** Back to "Ma journée", reloaded so an accepted cover shows up. */
  closeProposal(): void {
    this.proposal = null;
    void this.refresh();
  }
}

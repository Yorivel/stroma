/*
 * Stroma's own updates (the core's update.rs, VS Code's update service): the title bar's button, the Manage gear's
 * badge and its menu entry follow the core's state (`update-state` events); "Developer: Simulate Update" drives them
 * without a real update; and the reminder to update an outdated version (outdatedBuildReminder.ts). Moved out of
 * Workbench.svelte in #66.
 */
import { invoke } from '@tauri-apps/api/core';
import { age } from '#lib/markdown.ts';
import type { ActivityBadge, MenuEntry, UpdateState } from '#lib/types.ts';
import type { Workbench } from './context';

/** What the updates need of the workbench besides the shared context. */
export interface AppUpdateHost extends Workbench {
  /** Settings' Update: Show Outdated Build Reminder. */
  readonly remind: boolean;
  /** This version's release date (the changelog's; a development build has none). */
  readonly builtOn: number | undefined;
}

const DAY = 86_400_000;
/** How old a version is before the reminder shows, and how often it shows at most. */
const OUTDATED_BUILD_AGE = 60 * DAY;
const REMINDER_INTERVAL = 30 * DAY;

type Action = { label: string; run: () => void };

export class AppUpdate {
  state = $state<UpdateState>({ state: 'none' });
  /** Whether this build looks for updates (and `update-mode` isn't none): the Manage menu offers the check then. */
  enabled = $state(false);
  /** When the reminder last showed (State.toml). */
  reminderShown = $state<number | undefined>(undefined);
  /** The reminder showing: its message. */
  reminder = $state<string | null>(null);
  /** The reminder's actions, kept through the passing states (checking, downloading, restarting). */
  reminderActions = $state.raw<Action[]>([]);
  /** "Developer: Simulate Update" is driving the button (nothing is downloaded or installed). */
  #simulated = false;
  #host: AppUpdateHost;

  constructor(host: AppUpdateHost) {
    this.#host = host;
  }

  /** What the title bar's button shows (updateTitleBarEntry.ts): an update from the moment it is found, its download
   *  included (VS Code hides a background one; on a slow connection that left an update found and nothing to see).
   *  Checks stay out of sight. */
  title = $derived<UpdateState>(this.state.state === 'checking' ? { state: 'none' } : this.state);

  /** The Manage gear's badge (update.ts updateBadge). */
  badge = $derived.by((): ActivityBadge | null => {
    switch (this.state.state) {
      case 'available':
      case 'ready':
        return { kind: 'number', description: 'New Stroma update available.' };
      case 'checking':
        return { kind: 'progress', description: 'Checking for Stroma updates...' };
      case 'downloading':
        return { kind: 'progress', description: 'Downloading Stroma update...' };
      case 'restarting':
        return { kind: 'progress', description: 'Updating Stroma...' };
      default:
        return null;
    }
  });

  /** The update entry of the Manage and Help menus (update.ts's global activity actions; its Help menu's). */
  entry = $derived.by((): MenuEntry | null => {
    if (!this.enabled && !this.#simulated) return null;
    switch (this.state.state) {
      case 'none':
        return { label: 'Check for Updates...', run: () => this.check() };
      case 'checking':
        return { label: 'Checking for Updates...', disabled: true, run: () => {} };
      case 'available':
        return { label: 'Download Update (1)', run: () => this.press() };
      case 'downloading':
        return { label: 'Downloading Update...', disabled: true, run: () => {} };
      case 'ready':
        return { label: 'Restart to Update (1)', run: () => this.press() };
      case 'restarting':
        return { label: 'Installing Update...', disabled: true, run: () => {} };
    }
  });

  async load() {
    const view = await this.#host.call<{ state: UpdateState; enabled: boolean }>('update_state');
    if (view && !this.#simulated) {
      this.state = view.state;
      this.enabled = view.enabled;
    }
  }

  /** The core's `update-state` event (ignored while simulating). */
  take(state: UpdateState) {
    if (!this.#simulated) this.state = state;
  }

  /** "Check for Updates...": finding none, the core says so in Windows' dialog. */
  check() {
    invoke('check_for_updates').catch((e) => this.#host.notify('error', String(e)));
  }

  /** The update button: download what is available, or restart into what is ready. */
  press() {
    if (this.#simulated) return this.#simulateStep();
    const failed = (e: unknown) => this.#host.notify('error', String(e));
    if (this.state.state === 'available') invoke('download_update').catch(failed);
    else if (this.state.state === 'ready') invoke('restart_to_update').catch(failed);
  }

  /** "Developer: Simulate Update": the button through the states VS Code's goes through. */
  simulate() {
    this.#simulated = true;
    this.state = { state: 'available' };
  }

  /** The reminder, when this version is two months old, at most once in 30 days (a time in the future doesn't count:
   *  the clock was changed). */
  remindIfDue() {
    const { builtOn, remind } = this.#host;
    const now = Date.now();
    if (builtOn === undefined || now - builtOn < OUTDATED_BUILD_AGE || !remind) return;
    const shown = this.reminderShown;
    if (shown !== undefined && shown <= now && now - shown < REMINDER_INTERVAL) return;
    this.reminderShown = now;
    this.reminder = `This version of Stroma is ${age(now - builtOn)} old. Update to get the latest features and fixes.`;
  }

  /** The reminder's actions for the update state there is; the passing ones keep those shown. No download page:
   *  Stroma updates itself. */
  followState() {
    const actions = this.#reminderActionsFor(this.state.state);
    if (actions) this.reminderActions = actions;
  }

  #reminderActionsFor(state: UpdateState['state']): Action[] | undefined {
    if (!this.enabled) return [];
    switch (state) {
      case 'none':
        return [{ label: 'Check for Updates', run: () => this.check() }];
      case 'available':
        return [{ label: 'Download Update', run: () => this.press() }];
      case 'ready':
        return [{ label: 'Restart to Update', run: () => this.press() }];
      default:
        return undefined;
    }
  }

  /** The simulation's steps: it downloads over three seconds and installs nothing. */
  #simulateStep() {
    if (this.state.state === 'available') {
      this.state = { state: 'downloading', progress: 0 };
      const timer = setInterval(() => {
        const now = this.state;
        if (now.state !== 'downloading') clearInterval(timer);
        else if (now.progress >= 100) {
          clearInterval(timer);
          this.state = { state: 'ready' };
        } else this.state = { state: 'downloading', progress: now.progress + 5 };
      }, 150);
    } else if (this.state.state === 'ready') {
      this.state = { state: 'restarting' };
      setTimeout(() => {
        this.state = { state: 'none' };
        this.#simulated = false;
        this.#host.notify('info', 'Simulated update finished: nothing was installed.');
      }, 2000);
    }
  }
}

/*
 * The notifications model, as VS Code's (workbench/common/notifications.ts NotificationsModel, notificationsStatus.ts,
 * notificationsToasts.ts, notificationsCenter.ts): every notification stays in it until it is cleared; a toast is only
 * how a new one shows at first (its time running out hides the toast, not the notification); the centre lists them
 * all. One instance, shared by the toasts and the centre (Notifications.svelte) and the bell (the status bar, or the
 * title bar at the top right).
 */
import type { Notice, SettingValues, Severity } from '#lib/types.ts';

/** Where the toasts and the centre show (the `notifications-position` setting). */
export type NotificationsPosition = SettingValues['notifications-position'];

/** Missing means a warning, as the core's notices are. */
export const severityOf = (n: Notice): Severity => n.severity ?? 'warning';

export class NotificationsModel {
  /** Every notification not yet cleared, oldest first. */
  all = $state<Notice[]>([]);
  /** The ids showing as toasts (or waiting for room among the three that show), oldest first. */
  toasts = $state<string[]>([]);
  /** The centre shows. */
  centreVisible = $state(false);
  /** Added while the centre was closed, less those cleared meanwhile; showing or hiding the centre starts it over
   *  (notificationsStatus.ts newNotificationsCount). */
  unseen = $state(0);
  /** Bumped by every Show Notifications, also while the centre shows: its first row takes the focus each time
   *  (notificationsCenter.ts show). */
  shown = $state(0);
  /** Do Not Disturb: only errors show as toasts (notificationsModel: the others come in silent). Saved in State.toml. */
  doNotDisturb = $state(false);

  /** Adds notifications (one already there by id is left as it is). */
  add(...notices: Notice[]) {
    for (const n of notices) {
      if (this.all.some((m) => m.id === n.id)) continue;
      this.all.push(n);
      if (this.centreVisible) continue;
      this.unseen++;
      if (!this.doNotDisturb || severityOf(n) === 'error') this.toasts.push(n.id);
    }
  }

  /** Changes a notification in place (a task's message and progress). */
  update(id: string, change: Partial<Notice>) {
    this.all = this.all.map((n) => (n.id === id ? { ...n, ...change } : n));
  }

  /** The toast hides; the notification stays in the centre. */
  hideToast(id: string) {
    this.toasts = this.toasts.filter((t) => t !== id);
  }

  /** Every toast hides (Escape; the centre opening; Do Not Disturb turned on). */
  hideToasts() {
    this.toasts = [];
  }

  /** Clears a notification: gone from the toasts and the centre; the centre closes once it is empty. */
  clear(id: string) {
    if (!this.all.some((n) => n.id === id)) return;
    this.all = this.all.filter((n) => n.id !== id);
    this.hideToast(id);
    if (!this.centreVisible) this.unseen = Math.max(0, this.unseen - 1);
    else if (!this.all.length) this.hide();
  }

  /** Clear All Notifications: the centre closes first (notificationsCenter.ts clearAll). */
  clearAll() {
    this.hide();
    this.all = [];
    this.toasts = [];
    this.unseen = 0;
  }

  /** Show Notifications: the toasts hide, the centre shows. */
  show() {
    this.hideToasts();
    if (!this.centreVisible) this.unseen = 0;
    this.centreVisible = true;
    this.shown++;
  }

  hide() {
    if (this.centreVisible) this.unseen = 0;
    this.centreVisible = false;
  }

  toggle() {
    if (this.centreVisible) this.hide();
    else this.show();
  }

  /** Do Not Disturb on: the toasts and the centre hide (notificationsCenter.ts onDidChangeFilter). */
  setDoNotDisturb(on: boolean) {
    this.doNotDisturb = on;
    if (on) {
      this.hideToasts();
      this.hide();
    }
  }

  /** The bell's codicon (notificationsStatus.ts). */
  get bellIcon() {
    return `bell${this.doNotDisturb ? '-slash' : ''}${this.unseen ? '-dot' : ''}`;
  }

  /** The bell's hover (notificationsStatus.ts getTooltip). */
  get bellTip() {
    if (this.doNotDisturb) return 'Do Not Disturb Mode is Enabled';
    if (this.centreVisible) return 'Hide Notifications';
    if (!this.all.length) return 'No Notifications';
    if (!this.unseen) return 'No New Notifications';
    return this.unseen === 1 ? '1 New Notification' : `${this.unseen} New Notifications`;
  }
}

import { describe, expect, it, vi } from 'vitest';
import { NotificationsModel } from './notifications.svelte';
import type { Notice, Severity } from './types';

const notice = (id: string, severity: Severity = 'info'): Notice => ({ id, message: id, suggestion: '', severity });

describe('NotificationsModel (VS Code notificationsStatus.ts, notificationsCenter.ts)', () => {
  it('counts new ones while the centre is closed and starts over when it opens', () => {
    const m = new NotificationsModel();
    expect(m.bellIcon).toBe('bell');
    expect(m.bellTip).toBe('No Notifications');
    m.add(notice('a'), notice('b'));
    expect(m.unseen).toBe(2);
    expect(m.bellIcon).toBe('bell-dot');
    expect(m.bellTip).toBe('2 New Notifications');
    m.clear('a');
    expect(m.bellTip).toBe('1 New Notification');
    m.show();
    expect(m.unseen).toBe(0);
    expect(m.bellTip).toBe('Hide Notifications');
    m.add(notice('c'));
    expect(m.unseen).toBe(0); // (seen in the centre)
    m.hide();
    expect(m.bellTip).toBe('No New Notifications');
  });

  it('keeps one in sight that says the same again, however many come at once', () => {
    const m = new NotificationsModel();
    for (const id of ['1', '2', '3', '4', '5']) m.add({ ...notice(id), message: 'the same' });
    expect(m.toasts).toEqual(['5']);
  });

  it('keeps a notification once its toast hides; the centre hides the toasts', () => {
    const m = new NotificationsModel();
    m.add(notice('a'), notice('b'));
    m.hideToast('a');
    expect(m.toasts).toEqual(['b']);
    expect(m.all.map((n) => n.id)).toEqual(['a', 'b']);
    m.show();
    expect(m.toasts).toEqual([]);
    m.add(notice('c'));
    expect(m.toasts).toEqual([]); // (no toasts while the centre shows)
  });

  it('closes the centre once it is empty, and on Clear All', () => {
    const m = new NotificationsModel();
    m.add(notice('a'), notice('b'));
    m.show();
    m.clear('a');
    expect(m.centreVisible).toBe(true);
    m.clear('b');
    expect(m.centreVisible).toBe(false);
    m.add(notice('c'));
    m.show();
    m.clearAll();
    expect(m.centreVisible).toBe(false);
    expect(m.all).toEqual([]);
  });

  it('shows only errors as toasts in Do Not Disturb', () => {
    const m = new NotificationsModel();
    m.add(notice('a'));
    m.setDoNotDisturb(true);
    expect(m.toasts).toEqual([]);
    m.add(notice('w', 'warning'), notice('e', 'error'));
    expect(m.toasts).toEqual(['e']);
    expect(m.all).toHaveLength(3);
    expect(m.bellIcon).toBe('bell-slash-dot');
    expect(m.bellTip).toBe('Do Not Disturb Mode is Enabled');
  });

  it('pops up three at once; the rest are in the centre (notificationsToasts.ts SPAM_PROTECTION)', () => {
    vi.useFakeTimers();
    const m = new NotificationsModel();
    m.add(...['a', 'b', 'c', 'd', 'e'].map((id) => notice(id)));
    expect(m.toasts).toEqual(['a', 'b', 'c']);
    expect([m.all.length, m.unseen]).toEqual([5, 5]);
    vi.advanceTimersByTime(801);
    m.add(notice('f'));
    expect(m.toasts.at(-1)).toBe('f');
    vi.useRealTimers();
  });

  it('adds a notification only once by id', () => {
    const m = new NotificationsModel();
    m.add(notice('a'));
    m.add(notice('a'));
    expect(m.all).toHaveLength(1);
    expect(m.unseen).toBe(1);
  });

  it('puts one that says the same in the place of the older (notifications.ts addNotification)', () => {
    const m = new NotificationsModel();
    const failed = (id: string, label = 'Retry'): Notice => ({
      ...notice(id, 'error'),
      message: 'No connection',
      actions: [{ label, run: () => {} }],
    });
    m.add(failed('a'), notice('b'), failed('c'), failed('d', 'Continue'));
    expect(m.all.map((n) => n.id)).toEqual(['b', 'c', 'd']);
    expect(m.unseen).toBe(3);
  });

  it('leaves running work alone on Clear All', () => {
    const m = new NotificationsModel();
    m.add(notice('a'), { ...notice('task'), progress: null });
    m.clearAll();
    expect(m.all.map((n) => n.id)).toEqual(['task']);
    expect([m.toasts, m.clearable]).toEqual([['task'], false]);
  });
});

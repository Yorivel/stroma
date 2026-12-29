import { describe, expect, it, vi } from 'vitest';

const { invoke, confirm } = vi.hoisted(() => ({ invoke: vi.fn(), confirm: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('#lib/log.ts', () => ({ log: { info: () => {}, warn: () => {} } }));
vi.mock('#lib/tauri.ts', () => ({ confirm }));

import { API_ACCESS_PAGE, NexusAccount, resetAt, type NexusAccountHost } from './nexusaccount.svelte';
import type { OperationOptions, Operations } from './operations.svelte';
import type { AccountView, MenuEntry, NexusLimits } from '#lib/types.ts';

const signedOut = { available: false, account: null, signingIn: false, apiKey: false, refused: false } as AccountView;
const signedIn = { ...signedOut, apiKey: true, account: { name: 'Ana', avatar: null, premium: false } } as AccountView;
const labels = (entries: MenuEntry[]): string[] =>
  entries.flatMap((e) =>
    typeof e === 'object'
      ? [`${e.label}${e.disabled ? ' (off)' : ''}`, ...labels(e.submenu ?? []).map((l) => `> ${l}`)]
      : ['-'],
  );

function host(answers: Record<string, unknown> = {}, onboarding = false) {
  const [calls, log, cancels] = [[] as [string, unknown][], [] as string[], [] as (() => void)[]];
  invoke.mockClear().mockImplementation(async (command: string) => answers[command] ?? null);
  const h: NexusAccountHost = {
    call: async <T>(command: string, args?: Record<string, unknown>) => {
      calls.push([command, args]);
      return (answers[command] ?? null) as T;
    },
    notify: () => {},
    current: null,
    ask: () => {},
    onboarding,
    offerLinks: () => void log.push('offer links'),
    showTracked: () => void log.push('tracked'),
    showWhatFor: () => void log.push('what for'),
    operations: {
      run: async (o: OperationOptions, work: () => Promise<unknown>) => {
        log.push(`run ${o.id}: ${o.title}`);
        cancels.push(o.cancel!);
        return work();
      },
    } as unknown as Operations,
  };
  return { h, calls, log, cancels };
}

describe('NexusAccount', () => {
  it('asks once for the content settings, however many wait for them, and again for another account', async () => {
    const nexus = new NexusAccount(host({ nexus_adult: { shown: true, blurred: false } }).h);
    const asked = () => invoke.mock.calls.filter(([command]) => command === 'nexus_adult').length;
    nexus.account = signedIn;
    const before = asked();
    await Promise.all([nexus.readAdult(), nexus.readAdult()]);
    expect([asked() - before, nexus.adult.shown]).toEqual([1, true]);
    const reading = nexus.readAdult();
    nexus.account = { ...signedIn, account: { ...signedIn.account!, name: 'Ben' } };
    await Promise.all([reading, nexus.readAdult()]);
    expect([asked() - before, nexus.adult.shown]).toEqual([3, true]);
  });

  it('knows who is signed in, the same when the account is only read again', () => {
    const nexus = new NexusAccount(host().h);
    expect(nexus.who).toBeUndefined();
    nexus.account = signedOut;
    expect(nexus.who).toBeNull();
    nexus.account = signedIn;
    expect(nexus.who).toBe('Ana');
  });

  it('shows adult content only as the account signed in has it, and hides it when Nexus cannot say', async () => {
    const nexus = new NexusAccount(host({ nexus_adult: { shown: true, blurred: true } }).h);
    await nexus.readAdult();
    expect([nexus.adult.shown, invoke.mock.calls.some(([c]) => c === 'nexus_adult')]).toEqual([false, false]);
    nexus.account = signedIn;
    await nexus.readAdult();
    expect(nexus.adult).toEqual({ shown: true, blurred: true });
    // (another account: hidden at once, before its answer)
    nexus.account = { ...signedIn, account: { ...signedIn.account!, name: 'Ben' } };
    const reading = nexus.readAdult();
    expect(nexus.adult.shown).toBe(false);
    await reading;
    expect(nexus.adult.shown).toBe(true);
    invoke.mockRejectedValueOnce('offline');
    await nexus.readAdult();
    expect(nexus.adult.shown).toBe(false);
    nexus.account = signedOut;
    await nexus.readAdult();
    expect(nexus.adult.shown).toBe(false);
  });

  it("shows the browser sign-in's wait with a Cancel that ends it, as running work", async () => {
    const available = { ...signedOut, available: true };
    const { h, calls, log, cancels } = host({ nexus_account: available, nexus_sign_in: available });
    const nexus = new NexusAccount(h);
    await nexus.load();
    await nexus.signIn();
    expect(log).toEqual(['run nexus-sign-in: Signing in to Nexus Mods']);
    cancels[0]();
    expect(calls.at(-1)?.[0]).toBe('nexus_cancel_sign_in');
    expect(nexus.shown).toBe(false); // (not signed in: no account dialog, no links offered)
  });

  it("checks a kept sign-in with Nexus once, and shows Nexus's refusal on the Accounts item", async () => {
    const refreshed = { ...signedIn, account: { ...signedIn.account!, premium: true } };
    const { h, calls } = host({ nexus_account: signedIn, nexus_refresh: refreshed });
    const nexus = new NexusAccount(h);
    expect(labels(nexus.menu)).toEqual(['Loading... (off)']);
    await nexus.load();
    expect(calls.map(([c]) => c)).toEqual(['nexus_limits', 'nexus_account', 'nexus_refresh']);
    expect(nexus.account?.account?.premium).toBe(true);
    expect(nexus.badge).toBeNull();
    nexus.refused(true);
    expect(nexus.badge).toEqual({ kind: 'number', description: 'Sign in requested' });
    expect(labels(nexus.menu)).toEqual([
      'Sign In Again... (1)',
      '-',
      'Ana · Premium (off)',
      'Account Status...',
      '-',
      'Open Nexus Mods Profile (off)',
      'Tracked Mods',
      '-',
      'Sign Out',
    ]);
  });

  it("asks for a personal key on Nexus's page, keeps a refused one for another try, then shows the account", async () => {
    const { h, calls, log } = host({ nexus_account: signedOut });
    const nexus = new NexusAccount(h);
    await nexus.load();
    expect(labels(nexus.menu)).toEqual(['Sign In to Nexus Mods...', '-', 'What Signing In Is For', 'Open Nexus Mods']);
    await nexus.signIn();
    expect(calls.at(-1)).toEqual(['open_link', { url: API_ACCESS_PAGE }]);
    nexus.keyAsk!.key = ' bad ';
    invoke.mockRejectedValueOnce('Nexus Mods refused the key.');
    await nexus.useKey();
    expect(invoke).toHaveBeenLastCalledWith('nexus_use_api_key', { key: 'bad' });
    expect(nexus.keyAsk).toMatchObject({ error: 'Nexus Mods refused the key.', busy: false });
    invoke.mockResolvedValueOnce(signedIn);
    await nexus.useKey();
    expect(nexus.keyAsk).toBeNull();
    expect(nexus.shown).toBe(true);
    expect(log).toEqual(['offer links']);
  });

  it('lets a download wait for the sign-in, and goes on with it instead of showing the account', async () => {
    const { h, log } = host({ nexus_account: signedOut });
    const nexus = new NexusAccount(h);
    expect(await nexus.signInFor({ from: 'link' })).toBe(true); // (not known yet: Nexus says)
    await nexus.load();
    const goes = nexus.signInFor({ name: 'Better Minimap', from: 'page' });
    expect(nexus.waiting?.reason.name).toBe('Better Minimap');
    expect(await nexus.signInFor({ name: 'Another', from: 'page' })).toBe(false);
    await nexus.signIn();
    nexus.keyAsk!.key = 'good';
    invoke.mockResolvedValueOnce(signedIn);
    await nexus.useKey();
    expect(await goes).toBe(true);
    expect([nexus.waiting, nexus.shown, log]).toEqual([null, false, ['offer links']]);
    expect(await nexus.signInFor({ from: 'page' })).toBe(true); // (asked no more)
  });

  it('leaves the download with Not Now, and ends a sign-in begun for it', async () => {
    const available = { ...signedOut, available: true };
    const { h, calls } = host({ nexus_account: available });
    const nexus = new NexusAccount(h);
    await nexus.load();
    const goes = nexus.signInFor({ from: 'page' });
    invoke.mockReturnValueOnce(new Promise(() => {}));
    void nexus.signIn();
    expect(nexus.account?.signingIn).toBe(true); // (the card says that it waits for the browser)
    nexus.notNow();
    expect(await goes).toBe(false);
    expect([nexus.waiting, calls.at(-1)?.[0]]).toEqual([null, 'nexus_cancel_sign_in']);
  });

  it('signs out only when the user says so', async () => {
    const { h, calls } = host({ nexus_account: signedIn, nexus_sign_out: signedOut });
    const nexus = new NexusAccount(h);
    await nexus.load();
    confirm.mockResolvedValueOnce(false);
    await nexus.signOut();
    expect(nexus.account?.account?.name).toBe('Ana');
    confirm.mockResolvedValueOnce(true);
    await nexus.signOut();
    expect(calls.at(-1)?.[0]).toBe('nexus_sign_out');
    expect(nexus.account?.account).toBeNull();
  });

  it("shows the requests left, the hour's once the day's are used up", async () => {
    const limits = {
      dailyRemaining: 0,
      dailyLimit: 20000,
      dailyReset: 'not a time',
      hourlyRemaining: 312,
      hourlyLimit: 500,
      hourlyReset: null,
    } as NexusLimits;
    const nexus = new NexusAccount(host({ nexus_account: signedIn, nexus_limits: limits }).h);
    await nexus.load();
    await Promise.resolve();
    expect(nexus.apiItem?.text).toBe('Nexus API 312');
    expect(nexus.apiItem?.tip).toBe(
      `Nexus Mods API requests left\nToday: 0 of ${(20000).toLocaleString()}\nThis hour: 312 of 500`,
    );
    expect(resetAt('2026-12-16 00:35:21 +0000')).toMatch(/^, resets /);
    expect(resetAt(null)).toBe('');
  });

  it('says first when no request is left, and leads to the profile once its number is known', async () => {
    const { h, calls, log } = host({ nexus_limits: { dailyRemaining: 0, hourlyRemaining: 0 } });
    const nexus = new NexusAccount(h);
    await nexus.load();
    nexus.account = { ...signedIn, account: { ...signedIn.account!, name: 'Ana & Ben' } };
    expect(labels(nexus.menu)[0]).toBe('Requests Used Up for Now...');
    nexus.limits = { ...nexus.limits!, hourlyRemaining: 5 };
    expect(labels(nexus.menu)[0]).toBe('Ana & Ben · Free (off)');
    const pick = (label: string) => nexus.menu.forEach((e) => typeof e === 'object' && e.label === label && e.run());
    expect(labels(nexus.menu)).toContain('Open Nexus Mods Profile (off)');
    nexus.account = { ...signedIn, account: { ...signedIn.account!, id: '42' } };
    pick('Open Nexus Mods Profile');
    expect(calls.at(-1)).toEqual(['open_link', { url: 'https://www.nexusmods.com/users/42' }]);
    pick('Tracked Mods');
    expect(log).toEqual(['tracked']);
  });
});

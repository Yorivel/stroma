/*
 * The Nexus Mods account (#32): VS Code's Accounts item and menu (globalCompositeBar.ts), the sign-in and the API's
 * requests left in the status bar. Without Nexus's sign-in (until Nexus registers Stroma) signing in takes a personal
 * API key instead, as VS Code's GitHub sign-in falls back to a personal access token (github-authentication flows.ts
 * PatFlow): Nexus's page in the browser, then the key's form where the user looks on coming back (ApiKeyForm: in the
 * welcome step, else a dialog; the quick input at the window's top edge was easy to miss, the user found, 12-15).
 * Nexus tolerates personal keys while an app is in testing or for personal use only (API Acceptable Use Policy): the
 * key path goes before Stroma is public (docs/ROADMAP.md). Moved out of Workbench.svelte in #66.
 */
import { invoke } from '@tauri-apps/api/core';
import { log } from '#lib/log.ts';
import { confirm } from '#lib/tauri.ts';
import type { AccountView, AdultContent, ActivityBadge, MenuEntry, NexusLimits } from '#lib/types.ts';
import type { Workbench } from './context';
import type { Operations } from './operations.svelte';

/** What the account needs of the workbench besides the shared context. */
export interface NexusAccountHost extends Workbench {
  /** The welcome steps show (they tell what the account can do themselves, and ask for the key in place). */
  readonly onboarding: boolean;
  /** Shows the account's tracked mods: the open game's, or the page on the site. */
  showTracked(): void;
  /** Shows what signing in is for (the guide's page). */
  showWhatFor(): void;
  /** Offers to open Nexus Mods' links with Stroma (#46). */
  offerLinks(): void;
  readonly operations: Operations;
}

/** Nexus's API Access page, where a personal API key is made and copied. */
export const API_ACCESS_PAGE = 'https://www.nexusmods.com/users/myaccount?tab=api';

/** The account's settings on Nexus Mods, with Content Blocking in them. */
export const ACCOUNT_PAGE = 'https://www.nexusmods.com/users/myaccount';

/** Where an account is made. */
export const REGISTER_PAGE = 'https://users.nexusmods.com/register';

/** Nexus Mods' terms and privacy statement, linked under each sign-in as VS Code links GitHub's. */
export const NEXUS_TERMS = 'https://help.nexusmods.com/article/18-terms-of-service';
export const NEXUS_PRIVACY = 'https://help.nexusmods.com/article/20-privacy-policy';

/** What a sign-in is asked for: the mod or collection (`name`, where it is known), and how a free account goes on: on
 *  the mod's page, on each mod's of a collection, or at once with a link that came from the site. */
export interface SignInReason {
  name?: string;
  from: 'page' | 'collection' | 'link';
}

/** "<n> of <total>" with Nexus's count, as written. */
const ofTotal = (left: number, total: number | null) =>
  total === null ? left.toLocaleString() : `${left.toLocaleString()} of ${total.toLocaleString()}`;

/** A reset time as the user's clock says it ("" when Nexus's text isn't a time). Nexus writes
 *  "2026-12-16 00:35:21 +0000" (the day's count is a rolling 24 hours, not midnight). */
export function resetAt(text: string | null): string {
  const iso = text
    ?.trim()
    .replace(' ', 'T')
    .replace(/ ?([+-]\d{2}):?(\d{2})$/, '$1:$2');
  const at = iso ? new Date(iso) : null;
  return at && !Number.isNaN(at.getTime())
    ? `, resets ${at.toLocaleString(undefined, { weekday: 'short', hour: '2-digit', minute: '2-digit' })}`
    : '';
}

const ADULT_HIDDEN: AdultContent = { shown: false, blurred: false };

export class NexusAccount {
  /** Null until the core answers. */
  account = $state<AccountView | null>(null);
  /** The API key asked for (ApiKeyForm's state, in the welcome step or the dialog), null when not. */
  keyAsk = $state<{ key: string; error: string | null; busy: boolean } | null>(null);
  /** A download waits for a sign-in (its card: SignInFirst.svelte); `answer`: whether to go on. */
  waiting = $state.raw<{ reason: SignInReason; answer: (signedIn: boolean) => void } | null>(null);
  /** The account dialog (AccountTiers) shows. */
  shown = $state(false);
  /** The API's requests left (core: nexus/client.rs Limits): read once, then from each answer that changes them.
   *  Nexus allows a number a day, then a number an hour. */
  limits = $state<NexusLimits | null>(null);
  /** Whether adult mods and collections show: as the account has it on Nexus Mods (behind its age check), hidden until
   *  Nexus says. */
  adult = $state.raw<AdultContent>(ADULT_HIDDEN);
  /** Who is signed in (null: no one, undefined: not known yet). Stays the same when the account is only read again. */
  who = $derived(this.account ? (this.account.account?.name ?? null) : undefined);
  /** Each reading counts up: an older answer coming late (another account's) is dropped. */
  #adultAsked = 0;
  /** Whose choice `adult` is. */
  #adultOf: string | null | undefined;
  /** The reading under way: whoever asks meanwhile waits for it. */
  #adultRead: Promise<void> | null = null;
  #host: NexusAccountHost;

  constructor(host: NexusAccountHost) {
    this.#host = host;
  }

  /** VS Code's sign-in request on the Accounts item when Nexus refused the kept sign-in: its "1" badge. */
  badge = $derived.by<ActivityBadge | null>(() =>
    this.account?.account && this.account.refused ? { kind: 'number', description: 'Sign in requested' } : null,
  );

  /** The status bar's item while signed in: the requests left (the hour's once the day's are used up). */
  apiItem = $derived.by(() => {
    const l = this.limits;
    if (!this.account?.account || !l || l.dailyRemaining === null) return null;
    const left = l.dailyRemaining > 0 || l.hourlyRemaining === null ? l.dailyRemaining : l.hourlyRemaining;
    // (three lines: the hover breaks them, app.css .workbench-hover)
    const hour =
      l.hourlyRemaining === null
        ? ''
        : `\nThis hour: ${ofTotal(l.hourlyRemaining, l.hourlyLimit)}${resetAt(l.hourlyReset)}`;
    return {
      text: `Nexus API ${left.toLocaleString()}`,
      tip: `Nexus Mods API requests left\nToday: ${ofTotal(l.dailyRemaining, l.dailyLimit)}${resetAt(l.dailyReset)}${hour}`,
      run: () => (this.shown = true),
    };
  });

  /** The Accounts menu (#131): "Loading..." until the core answers, then what to do and what there is. An account that needs
   *  something says so first. */
  menu = $derived.by<MenuEntry[]>(() => {
    const account = this.account;
    if (!account) return [{ label: 'Loading...', disabled: true, run: () => {} }];
    if (!account.account)
      return [
        { label: 'Sign In to Nexus Mods...', disabled: account.signingIn, run: () => void this.signIn() },
        'separator',
        { label: 'What Signing In Is For', run: () => this.#host.showWhatFor() },
        { label: 'Open Nexus Mods', run: () => this.#site('') },
      ];
    const { id, name, premium } = account.account;
    // (VS Code's sign-in request; "(1)" for the badge it counts)
    const needs: MenuEntry[] = account.refused
      ? [{ label: 'Sign In Again... (1)', run: () => void this.signIn() }, 'separator']
      : this.usedUp
        ? [{ label: 'Requests Used Up for Now...', run: () => (this.shown = true) }, 'separator']
        : [];
    return [
      ...needs,
      { label: `${name} · ${premium ? 'Premium' : 'Free'}`, disabled: true, run: () => {} },
      { label: 'Account Status...', run: () => (this.shown = true) },
      'separator',
      // (its number comes with the first answer of Nexus)
      { label: 'Open Nexus Mods Profile', disabled: !id, run: () => this.#site(`users/${id}`) },
      { label: 'Tracked Mods', run: () => this.#host.showTracked() },
      'separator',
      { label: 'Sign Out', run: () => void this.signOut() },
    ];
  });

  /** No request is left, neither the day's nor the hour's. */
  usedUp = $derived(this.limits?.dailyRemaining === 0 && !this.limits.hourlyRemaining);

  #site(page: string) {
    void this.#host.call('open_link', { url: `https://www.nexusmods.com/${page}` });
  }

  /** Signed in from before: the sign-in is checked with Nexus once (the account as it is now, and the API's limits).
   *  A refused one (a replaced or revoked key), then or at any later request, puts the sign-in request on the
   *  Accounts item (no pop-up, the user chose 12-15). */
  async load() {
    const call = this.#host.call;
    void call<NexusLimits>('nexus_limits').then((l) => l && (this.limits = l));
    const v = await call<AccountView>('nexus_account');
    if (!v) return;
    this.account = v;
    if (v.account) this.account = (await call<AccountView>('nexus_refresh')) ?? this.account;
  }

  /** Reads what the account shows of adult content (it is changed on the site); not known: hidden. */
  readAdult(): Promise<void> {
    if (this.#adultRead && this.#adultOf === this.who) return this.#adultRead;
    const read = this.#readAdult().finally(() => {
      if (this.#adultRead === read) this.#adultRead = null;
    });
    return (this.#adultRead = read);
  }

  async #readAdult() {
    const asked = ++this.#adultAsked;
    const name = this.who;
    if (name !== this.#adultOf) this.adult = ADULT_HIDDEN; // (another account: hidden until it is known)
    this.#adultOf = name;
    if (!name) return;
    const read = await invoke<AdultContent>('nexus_adult').catch((e: unknown) => {
      log.warn(`Nexus Mods' content settings: ${e}`);
      return ADULT_HIDDEN;
    });
    if (asked === this.#adultAsked) this.adult = read;
  }

  /** Nexus refused the kept sign-in (`nexus-refused`), or took it again. */
  refused(refused: boolean) {
    if (this.account) this.account = { ...this.account, refused };
  }

  async signIn() {
    if (this.account?.available) {
      if (this.account.signingIn) return;
      this.account = { ...this.account, signingIn: true };
      // (VS Code's "Signing in to github.com...": the browser has the sign-in; Cancel ends the wait)
      const view = await this.#host.operations.run(
        {
          id: 'nexus-sign-in',
          title: 'Signing in to Nexus Mods',
          failed: "Couldn't sign in to Nexus Mods",
          again: () => void this.signIn(),
          cancel: () => void this.#host.call('nexus_cancel_sign_in'),
        },
        () => invoke<AccountView>('nexus_sign_in'),
      );
      if (this.account) this.account = { ...this.account, signingIn: false };
      this.#connected(view);
      return;
    }
    this.keyAsk = { key: '', error: null, busy: false };
    await this.#host.call('open_link', { url: API_ACCESS_PAGE });
  }

  /** Sign In with the key typed: Nexus's refusal shows under the input, which stays for another try. */
  async useKey() {
    const ask = this.keyAsk;
    if (!ask || ask.busy) return;
    ask.busy = true;
    ask.error = null;
    try {
      const view = await invoke<AccountView>('nexus_use_api_key', { key: ask.key.trim() });
      // (closed while the key was checked: cancelled, so nothing stays signed in)
      if (!this.keyAsk) return void (await this.#host.call('nexus_sign_out'));
      this.keyAsk = null;
      this.#connected(view);
    } catch (e) {
      if (this.keyAsk) this.keyAsk = { ...this.keyAsk, error: String(e), busy: false };
    }
  }

  /** Whether a download can go on: at once when someone is signed in (or it isn't known yet), else after the sign-in
   *  the card asks for. False: not now. */
  signInFor(reason: SignInReason): Promise<boolean> {
    if (!this.account || this.account.account) return Promise.resolve(true);
    if (this.waiting) return Promise.resolve(false); // (one is asked about already)
    return new Promise((resolve) => {
      this.waiting = {
        reason,
        answer: (signedIn) => {
          this.waiting = null;
          resolve(signedIn);
        },
      };
    });
  }

  /** Not Now: a sign-in begun in the card ends with it. */
  notNow() {
    this.keyAsk = null;
    if (this.account?.signingIn) void this.#host.call('nexus_cancel_sign_in');
    this.waiting?.answer(false);
  }

  async signOut() {
    const name = this.account?.account?.name;
    if (!name || !(await confirm(`Sign out of '${name}'?`, '', '&Sign Out'))) return;
    this.account = (await this.#host.call<AccountView>('nexus_sign_out')) ?? this.account;
  }

  /** The account after a sign-in: once connected, a download that waited goes on, else Stroma says what it can do with
   *  the account (the welcome step shows that itself, else the account dialog). It offers to open Nexus's links (#46). */
  #connected(view: AccountView | null) {
    this.account = view ?? this.account;
    if (!view?.account) return;
    if (this.waiting) this.waiting.answer(true);
    else if (!this.#host.onboarding) this.shown = true;
    this.#host.offerLinks();
  }
}

<script lang="ts">
  /*
   * What the signed-in Nexus Mods account can do in Stroma (#46; the approved mockup B, docs/mockups/account-tiers.html):
   * "Signed in as <name>" with a Free or Premium badge, then a list: what the account does, ticked, and for a free
   * account Premium's extras after it, dimmed with a lock and a "Premium" tag, then where Premium is had. Shown in the
   * welcome step once signed in, and in the account dialog (after signing in from the Accounts menu, and its Account
   * Status...).
   *
   * Its rows are `#lib/account.ts`'s (kept current there).
   */
  import { accountRows } from '#lib/account.ts';
  import type { AccountView } from '#lib/types.ts';

  let {
    account,
    onlink,
  }: {
    account: NonNullable<AccountView['account']>;
    /** Opens a link in the browser. */
    onlink: (url: string) => void;
  } = $props();

  /** Nexus Mods' Premium page. */
  const PREMIUM_PAGE = 'https://www.nexusmods.com/premium';

  const premium = $derived(account.premium);
  const rows = $derived(accountRows(premium));
</script>

<div class="account-tiers">
  <div class="signed">
    <span class="codicon codicon-check" aria-hidden="true"></span>
    <span>Signed in as <b>{account.name}</b></span>
    <span class={['badge', { premium }]}>{premium ? 'Premium' : 'Free'}</span>
  </div>
  <ul>
    {#each rows as row (row.text + row.locked)}
      <li class={{ locked: row.locked }}>
        <span class="codicon {row.locked ? 'codicon-lock' : 'codicon-check'}" aria-hidden="true"></span>
        <span>
          {row.text}{#if row.locked}<span class="tag">Premium</span>{/if}
        </span>
      </li>
    {/each}
  </ul>
  {#if !premium}
    <div class="more">
      Premium is Nexus Mods' own subscription.
      <a href={PREMIUM_PAGE} onclick={(e) => (e.preventDefault(), onlink(PREMIUM_PAGE))}>Get Premium</a>
    </div>
  {/if}
</div>

<style>
  .account-tiers {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    color: var(--fg);
  }
  .signed {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  /* (the welcome step's own "signed in" check: the description colour, as VS Code's) */
  .signed .codicon {
    color: var(--fg-description);
  }
  /* (VS Code's badge colours; Premium in the warning gold, Nexus's own orange being a brand colour) */
  .badge {
    padding: 1px 8px;
    border-radius: 10px;
    font-size: 11px;
    font-weight: 600;
    line-height: 16px;
    background: var(--badge-bg);
    color: var(--badge-fg);
  }
  .badge.premium {
    background: var(--warning);
    color: #1e1e1e;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    gap: 8px;
    padding: 4px 0;
    line-height: 18px;
  }
  li .codicon {
    flex: none;
    margin-top: 1px;
  }
  li.locked {
    color: var(--fg-description);
  }
  .tag {
    margin-left: 6px;
    padding: 0 6px;
    border-radius: 8px;
    font-size: 10px;
    font-weight: 600;
    background: color-mix(in srgb, var(--warning) 20%, transparent);
    color: var(--warning);
  }
  .more {
    color: var(--fg-description);
  }
  .more a {
    color: var(--fg-link);
    text-decoration: none;
  }
  .more a:hover {
    color: var(--fg-link-active);
    text-decoration: underline;
  }
</style>

import type { AdultContent } from '#lib/types.ts';

/** What of a Nexus Mods page has pictures. */
interface Pictured {
  adult: boolean;
  pictureUrl?: string | null;
  thumbnailUrl: string | null;
}

/** Whether an adult mod's or collection's pictures show: only as the account has it on Nexus Mods. */
export const adultPictures = (account: AdultContent): boolean => account.shown && !account.blurred;

/** `page` as it may show: an adult one without its pictures, unless the account shows them. */
export const pictured = <T extends Pictured>(page: T, account: AdultContent): T =>
  page.adult && !adultPictures(account) ? { ...page, pictureUrl: null, thumbnailUrl: null } : page;

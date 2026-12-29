/**
 * What SvelteKit does with an error in the page: it hands on "Internal Error" only (also to a Guard's boundary), so the
 * error itself goes into the log here.
 */
import type { HandleClientError } from '@sveltejs/kit/hooks';
import { log } from '#lib/log.ts';

export const handleError: HandleClientError = ({ error }) => {
  log.error(`in the page: ${error instanceof Error ? (error.stack ?? error.message) : JSON.stringify(error)}`);
};

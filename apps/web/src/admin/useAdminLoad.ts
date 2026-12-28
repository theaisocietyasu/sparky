import { describeError } from "../engine/request";
import { useLoad } from "../engine/useLoad";

const WORDING = {
  401: "Your session ended. Sign in again.",
  403: "This needs the Manage Server role in the Discord server.",
  501: "This engine keeps no admin store.",
};

/** What a failed admin call tells the moderator. */
const describeRefusal = (error: unknown) => describeError(error, WORDING);

/** Loads what an admin page shows. change sends a change and loads the page again, or says why it was refused. */
export const useAdminLoad = <T,>(load: () => Promise<T>) => {
  const { data, error, reload, setError } = useLoad(load, describeRefusal);
  const change = (request: Promise<unknown>) => request.then(reload).catch((error: unknown) => setError(describeRefusal(error)));
  return { data, error, change };
};

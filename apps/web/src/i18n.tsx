// Text of the current language for components; view models get it from their `lang`.
import { createContext, useContext } from "react";
import { messages, type Messages } from "@edt/core";

export const MessagesContext = createContext<Messages>(messages("fr"));

export function useT(): Messages {
  return useContext(MessagesContext);
}

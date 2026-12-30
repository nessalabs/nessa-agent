import { configureStore, isPlain } from "@reduxjs/toolkit"

import {
  conversationHistoryReducer,
  attachmentResourceUsage,
  AttachmentResource,
  conversationReducer,
} from "./conversation/adapters/store/slice"
import { createControlTurns } from "./conversation/adapters/store/control-turns"
import { sessionReducer } from "./session/adapters/store/slice"

import {
  createDependencies,
  createPreparedOperationTable,
  type AppDependencies,
} from "./composition/dependencies"

export type StoreDependencies = Pick<
  AppDependencies,
  "attachments" | "canChoosePaths" | "conversation"
>

export function makeStore(dependencies: StoreDependencies = createDependencies()) {
  const preparedOperations = createPreparedOperationTable()
  const store = configureStore({
    middleware: (getDefaultMiddleware) =>
      getDefaultMiddleware({
        serializableCheck: {
          isSerializable: (value: unknown) =>
            isPlain(value) || AttachmentResource.is(value),
        },
        thunk: {
          extraArgument: {
            conversation: dependencies.conversation,
            canChoosePaths: dependencies.canChoosePaths,
            preparedOperations,
            controlTurns: createControlTurns(),
          },
        },
      }),
    reducer: {
      conversation: conversationReducer,
      conversationHistory: conversationHistoryReducer,
      session: sessionReducer,
    },
  })
  store.subscribe(() => {
    preparedOperations.prune(store.getState().conversation.conversations)
    dependencies.attachments.retain(
      attachmentResourceUsage(store.getState().conversation),
    )
  })
  return store
}

export type AppStore = ReturnType<typeof makeStore>
export type RootState = ReturnType<AppStore["getState"]>
export type AppDispatch = AppStore["dispatch"]

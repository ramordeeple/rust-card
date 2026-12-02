# Java test parity

The Spring source has 42 test methods in nine classes. One method supplies four amounts, giving 45 cases. Each row names the Rust test that exercises the same behavior. Run all cases with `scripts/test`. With test service URLs configured, `cargo test --locked --test api <name>` runs a single case.

## ApplicationIT

| Java test | Rust integration test |
| --- | --- |
| `contextLoads` | `cache::reads::context_loads` |

## CardAccessIT

| Java test | Rust integration test |
| --- | --- |
| `foreignCardDetailsMustBeDeniedOnColdCache` | `access::ownership::foreign_card_details_must_be_denied_on_cold_cache` |
| `foreignCardDetailsMustBeDeniedOnWarmCache` | `access::ownership::foreign_card_details_must_be_denied_on_warm_cache` |
| `foreignBalanceIsDenied` | `access::ownership::foreign_balance_is_denied` |
| `cardListContainsOnlyOwnedCards` | `access::ownership::card_list_contains_only_owned_cards` |
| `transferCannotDebitForeignCard` | `access::payments::transfer_cannot_debit_foreign_card` |
| `foreignCardCannotBeBlockedOrUsedForLoadTest` | `access::ownership::foreign_card_cannot_be_blocked_or_used_for_load_test` |
| `foreignUserCannotReplayOwnersTransfer` | `access::payments::foreign_user_cannot_replay_owners_transfer` |
| `anonymousUserCannotReadCards` | `access::authorization::anonymous_user_cannot_read_cards` |
| `foreignRecipientAndTopUpAreRejected` | `access::payments::foreign_recipient_and_top_up_are_rejected` |

## CardCacheIT

| Java test | Rust integration test |
| --- | --- |
| `committedTransferMustRefreshRedisCardDetails` | `cache::reads::committed_transfer_must_refresh_redis_card_details` |
| `topUpMustCommitAndInvalidateRedis` | `cache::reads::top_up_must_commit_and_invalidate_redis` |
| `evictionIsDeferredUntilOuterTransactionCommits` | `cache::commit::eviction_is_deferred_until_outer_transaction_commits` |
| `rollbackPreservesCacheAndBalances` | `cache::commit::rollback_preserves_cache_and_balances` |
| `lateCacheFillCannotMakeNextReadReturnOldBalance` | `cache::reads::late_cache_fill_cannot_make_next_read_return_old_balance` |
| `userBlockPersistsAndInvalidatesCachedStatus` | `cache::status::user_block_persists_and_invalidates_cached_status` |
| `adminStatusChangesAndDeletionInvalidateCache` | `cache::status::admin_status_changes_and_deletion_invalidate_cache` |

## CardControllerTest

| Java test | Rust integration test |
| --- | --- |
| `shouldReturnPagedCards` | `cards::queries::should_return_paged_cards` |

## CardMapperTest

| Java test | Rust integration test |
| --- | --- |
| `toDtoReturnsNullWhenCardIsNull` | `cards::projection::missing_card_has_no_dto` |
| `toDtoMasksNumberAndCopiesBasicFields` | `cards::projection::to_dto_masks_number_and_copies_basic_fields` |
| `toDtoMasksUnknownLast4AsQuestionMarks` | `cards::projection::to_dto_masks_unknown_last4_as_question_marks` |

## CardServiceTest

| Java test | Rust integration test |
| --- | --- |
| `createCardSuccess` | `cards::projection::create_card_success` |
| `findMyCardsWithFilterAndPagination` | `cards::queries::find_my_cards_with_filter_and_pagination` |
| `getBalanceSuccess` | `cards::queries::get_balance_success` |
| `requestBlockCardSuccess` | `cards::status::request_block_card_success` |
| `requestBlockCardAlreadyBlockedFails` | `cards::status::request_block_card_already_blocked_fails` |

## SecurityIT

| Java test | Rust integration test |
| --- | --- |
| `adminEndpointsShouldBeForbiddenForUser` | `access::authorization::admin_endpoints_should_be_forbidden_for_user` |
| `adminEndpointsShouldBeAccessibleForAdmin` | `access::authorization::admin_endpoints_should_be_accessible_for_admin` |
| `anonymousUserCannotAccessAdminEndpoints` | `access::authorization::anonymous_user_cannot_access_admin_endpoints` |
| `userCannotBlockActivateOrDeleteCardsAsAdmin` | `access::authorization::user_cannot_block_activate_or_delete_cards_as_admin` |

## TransferIT

| Java test | Rust integration test |
| --- | --- |
| `insufficientFundsRollBackBothBalancesAndLedger` | `transfers::validation::insufficient_funds_roll_back_both_balances_and_ledger` |
| `transferToSameCardIsRejected` | `transfers::validation::transfer_to_same_card_is_rejected` |
| `concurrentWithdrawalsDoNotCreateNegativeBalance` | `transfers::concurrency::concurrent_withdrawals_do_not_create_negative_balance` |
| `oppositeTransfersMustCompleteWithoutDeadlock` | `transfers::concurrency::opposite_transfers_must_complete_without_deadlock` |
| `simultaneousTopUpsDoNotLoseMoney` | `transfers::concurrency::simultaneous_top_ups_do_not_lose_money` |
| `invalidAmountsCannotChangeBalancesOrCreateTransfers` | `transfers::validation::invalid_amount_null` |
| `invalidAmountsCannotChangeBalancesOrCreateTransfers` | `transfers::validation::invalid_amount_zero` |
| `invalidAmountsCannotChangeBalancesOrCreateTransfers` | `transfers::validation::invalid_amount_negative` |
| `invalidAmountsCannotChangeBalancesOrCreateTransfers` | `transfers::validation::invalid_amount_fractional_cent` |
| `transferWithFractionOfCentIsRejectedByService` | `transfers::validation::transfer_with_fraction_of_cent_is_rejected_by_service` |
| `topUpWithFractionOfCentIsRejectedByService` | `transfers::validation::top_up_with_fraction_of_cent_is_rejected_by_service` |

## TransferServiceImplTest

| Java test | Rust integration test |
| --- | --- |
| `shouldTransferFundsAndPersist` | `transfers::ledger::should_transfer_funds_and_persist` |
| `shouldReturnExistingTransferWhenIdempotent` | `transfers::ledger::should_return_existing_transfer_when_idempotent` |
| `shouldFailWhenSourceCardNotFoundOrNotOwned` | `transfers::ledger::should_fail_when_source_card_not_found_or_not_owned` |
| `reverseTransferLocksCardsInAscendingIdOrder` | `transfers::concurrency::reverse_transfer_locks_cards_in_ascending_id_order` |

The missing-card case exercises the HTTP 404 produced by an absent SQLx row. The unknown-last-four case permits a null value in its isolated test database to exercise the Java mapper’s fallback. The fractional-cent cases exercise the amount validator through both transfer handlers and check the HTTP validation error and unchanged ledger. The two transaction-boundary cases pause PostgreSQL at a deferred trigger and inspect Redis and balances from outside the pending transaction. The late-fill case replays the old Redis write after commit.

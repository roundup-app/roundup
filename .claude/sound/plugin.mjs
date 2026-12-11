import check0 from "./abstraction/generics-only-for-a-real-relationship-between-inputs-and-output.check.mjs";
import check1 from "./control-flow/lookup-table-over-conditional-chain.check.mjs";
import check2 from "./control-flow/single-expression-construction.check.mjs";
import check3 from "./effects/side-effects-visible-at-the-call-site.check.mjs";
import check4 from "./naming/predicate-names-ask-a-question.check.mjs";
import check5 from "./resilience/external-call-timeout.check.mjs";
import check6 from "./resilience/steady-state-not-growth-state.check.mjs";
import check7 from "./types/parse-dont-validate-at-every-untyped-boundary.check.mjs";
import check8 from "./types/static-domain-tables-use-as-const-satisfies.check.mjs";
import check9 from "./placement/import-points-toward-stabler-code.check.mjs";

export default { meta: { name: 'sound' }, rules: { "generics-only-for-a-real-relationship-between-inputs-and-output": check0, "lookup-table-over-conditional-chain": check1, "single-expression-construction": check2, "side-effects-visible-at-the-call-site": check3, "predicate-names-ask-a-question": check4, "external-call-timeout": check5, "steady-state-not-growth-state": check6, "parse-dont-validate-at-every-untyped-boundary": check7, "static-domain-tables-use-as-const-satisfies": check8, "import-points-toward-stabler-code": check9 } };

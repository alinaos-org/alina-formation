# Decision matrix

**Base case** — a small engineering team with a useful Linux prototype and no demonstrated independent controller buyer. The choice is a portfolio allocation. Deferring the controller is a valid answer. A scores well because users can test the original outcome sooner and with fewer dependencies. It provides the least new information about native interoperability.

Score each option from **1** (severe disadvantage) through **3** (workable with material tradeoffs) to **5** (strong fit or already demonstrated advantage). Higher always means more attractive. Multiply each rating by its weight, sum and multiply by 20 divided by the sum of weights. Each supplied profile totals 100. A's balanced weighted sum is 413 of 500. Scores express relative judgments. They cannot predict financial return or the probability of success.

The balanced profile puts 23 points on security, reliability and maintenance, 29 on vision, feasibility, reuse and near-term speed, 18 on simplicity, infrastructure, opportunity cost and team fit, 13 on commercial potential and differentiation, and 17 on extensibility, independence, scale and ecosystem value. The [raw file](scores.csv) contains all 18 weights for each scenario and every rating. The [interactive assessment](index.html#weights) allows custom weights.

| Criterion | Weight | A | B | C | D | E | F | G | Main scoring anchor |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| Vision fit | 9 | 5 | 4 | 1 | 2 | 3 | 4 | 5 | Preserves one-model entry and the decision outcome. A and G do. A fork abandons that priority. |
| Technical feasibility | 8 | 4 | 3 | 2 | 2 | 3 | 4 | 4 | More privilege and unsupported interfaces reduce confidence. A still owes reliability work. |
| Code reuse | 3 | 5 | 4 | 3 | 2 | 3 | 4 | 4 | Reward demonstrable fit of working components. A keeps them. D starts anew. |
| Prototype speed | 4 | 5 | 4 | 3 | 2 | 3 | 2 | 4 | Time to observe the first useful behavior. A already runs. C inherits a demo. |
| Market speed | 5 | 5 | 3 | 2 | 2 | 2 | 2 | 4 | Time to the option’s own useful limited pilot, with quality gates. |
| Build simplicity | 5 | 5 | 2 | 1 | 1 | 2 | 1 | 4 | Count authority boundaries and release surfaces. A or a small G has fewer. |
| Maintenance ease | 8 | 4 | 2 | 1 | 1 | 2 | 1 | 3 | Ongoing compatibility, incident and migration load. A still depends on several clients. |
| Extensibility | 5 | 3 | 4 | 2 | 4 | 5 | 5 | 4 | Can add consumers without invasive changes. E and F gain from explicit contracts. |
| Commercial potential | 6 | 3 | 3 | 3 | 3 | 4 | 4 | 3 | Assess plausible buyers and budget, discounting unvalidated demand. No 5 awarded. |
| Differentiation | 7 | 3 | 2 | 2 | 3 | 3 | 4 | 4 | Reward harder-to-copy outcomes. Cross-client evidence may help. A generic launcher is weak. |
| Vendor independence | 4 | 4 | 3 | 2 | 2 | 3 | 4 | 4 | Measure continued utility after loss of a vendor. Local evidence survives more readily than a fleet promise. |
| Security | 8 | 4 | 2 | 2 | 2 | 3 | 3 | 4 | Score attack surface and achievable least privilege with this team, excluding unproved safeguards. |
| Reliability | 7 | 4 | 2 | 2 | 2 | 3 | 3 | 4 | Recovery and fault isolation matter more than a happy-path demo. New services add failure modes. |
| Scalability | 3 | 3 | 3 | 2 | 3 | 4 | 5 | 3 | Number of concurrent sessions, hosts and consumers that the target design can support. |
| Infrastructure economy | 3 | 5 | 4 | 2 | 2 | 2 | 2 | 4 | Fewer always-on, hosted and privileged dependencies score higher. |
| Opportunity cost avoided | 5 | 5 | 2 | 1 | 1 | 2 | 2 | 4 | Protects time for the core workflow and postpones costly commitments. |
| Small team fit | 5 | 5 | 2 | 2 | 1 | 2 | 2 | 4 | Accounts for on-call breadth, release burden and specialist staffing. |
| Alina foundation | 5 | 3 | 3 | 2 | 3 | 5 | 5 | 4 | Supports multiple Alina surfaces while preserving standalone use. E and F have the broadest reach. |

## Sensitivity

| Priority | A | B | C | D | E | F | G | First |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| Balanced | 82.6 | 55.8 | 37.2 | 41.6 | 59.6 | 63.0 | 78.4 | **A** |
| Ship | 89.6 | 55.6 | 36.8 | 35.8 | 52.6 | 53.0 | 79.0 | **A** |
| Ecosystem | 71.6 | 57.4 | 40.0 | 51.8 | 73.2 | 78.0 | 76.2 | **F** |
| Commercial | 75.6 | 54.6 | 41.6 | 47.8 | 63.2 | 68.4 | 75.0 | **A** |
| Assurance | 76.6 | 51.0 | 37.8 | 44.8 | 63.0 | 68.4 | 78.2 | **G** |

- **Ship** gives 19 points to speed and rewards low ongoing load. This is the strongest case for A.
- **Ecosystem** gives 39 to foundation, extensibility and scale. F wins even without a stand-alone desktop, by 1.8 points over G. That advantage depends on additional consumers actually materializing.
- **Commercial** gives 36 to revenue potential and differentiation. A and G are effectively tied. This cannot validate a market.
- **Assurance** gives 27 to security and reliability and 23 to differentiation and vendor independence. G wins narrowly because of the assumed value of verifiable handoffs. A and G have equal absolute security and reliability ratings here. Changing those two weights alone cannot reverse their order.

### What would move the answer?

1. A leads G by 4.2 points. Moving 11 weight points from criteria where A leads by one to differentiation and foundation where G leads by one swings 4.4 points. Alternatively, evidence raising G's commercial and differentiation ratings by one each and lowering A's reliability by one reduces the gap to 0.2. A single false claim of safe recovery would also trip a hard gate independently of scoring.
2. If controller delivery is mandatory, remove A and G from the eligible set. **F at 63.0** then leads E at 59.6 and B at 55.8. For an immediate release under the Ship profile, B leads that subset. A headless broker can still be private and local.
3. The balanced ordering is sensitive to counting related resource criteria. Removing both prototype and market speed plus opportunity cost and team fit, then renormalizing the remaining 81 points, gives A **78.5** and G **78.0**. Treat that as a tie. A and F face different kinds of risk. A could deliver something buyers ignore. F could solve an expensive problem for too few buyers.
4. A calibration change of one rating point on an eight-weight criterion changes the total by 1.6. Several plausible scoring errors can overturn a small lead. The numerical ranking informs the decision. It cannot legalize a prohibited route or rescue a product with no observed use.

**Hard gates apply before ranking.** No entitlement, no execution. No containment, no untrusted actions. No enforceable cap, no promise of bounded paid autonomy. No verified authority over an active session, no takeover. The universal guarantee fails these gates under every option.

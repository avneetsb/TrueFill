# RFC-0051: Multi-Entity / Family PAN Partitioning Inside One TrueFill Installation

- **Original ID:** `RFC-C21-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C21 Tax](../spec/components/C21_indian_itr_tax_accounting.md)
- **Owning Spec Section:** [`RFC-C21-01` — Multi-Entity / Family PAN Partitioning Inside One TrueFill Installation (Promoted Into v1)](../spec/components/C21_indian_itr_tax_accounting.md#rfc-c21-01--multi-entity--family-pan-partitioning-inside-one-truefill-installation-promoted-into-v1)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Status:** Promoted into **v1 Scope**.
- **Design:** Exposes an entity selector in the UI Tax Desk backed by `tax_entities.pan_entity_id` so each Individual, HUF, or family PAN maintains strict independent FIFO queues, Sec 112A exemptions (`₹1,25,000` per PAN), Sec 44AB thresholds, and CA export packs without installing a second TrueFill stack.

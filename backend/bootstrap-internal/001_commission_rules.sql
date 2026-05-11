-- Bootstrap Internal: Commission Rules
-- Description: Seed commission_rules with all stakeholder-provided rates for dentist, assistant, assistant_2, and receptionist.
-- Source: docs/commissions/README.md (Commission Rate Summary)

-- ═══════════════════════════════════════════════════════════════════════════════
-- DENTIST COMMISSIONS (clinical_role = 'primary')
-- Note: 'primary' role rules also apply to 'assisting' dentists (split logic in engine)
-- ═══════════════════════════════════════════════════════════════════════════════

-- ── General Services ──────────────────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Oral Prophylaxis', 'percent', 3000, 'procedure', 'Dentist: 30% of procedure fee');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Restoration%Posterior%', 'fixed', 15000, 'surface', 'Dentist: ₱150/surface — Posterior restoration (₱800)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Restoration%Anterior%', 'fixed', 20000, 'surface', 'Dentist: ₱200/surface — Anterior restoration (₱1,000)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Onlay%', 'fixed', 100000, 'procedure', 'Dentist: ₱1,000 per onlay');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Inlay%', 'fixed', 100000, 'procedure', 'Dentist: ₱1,000 per inlay');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Fluoride%', 'fixed', 20000, 'procedure', 'Dentist: ₱200 per fluoride application');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Extraction%', 'percent', 3000, 'procedure', 'Dentist: 30% of extraction fee');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Odontectomy%', 'percent', 3000, 'procedure', 'Dentist: 30% of odontectomy fee');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Direct Veneer%', 'percent', 3000, 'procedure', 'Dentist: 30% of direct veneer fee');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Consultation%', 'percent', 3000, 'procedure', 'Dentist: 30% of consultation/dental cert fee');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Dental Cert%', 'percent', 3000, 'procedure', 'Dentist: 30% of dental cert fee');

-- Note: X-ray & Anesthesia explicitly have NO commission for dentists (no rule = no commission)

-- ── Orthodontics ──────────────────────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Metal Braces%Package 1%', 'fixed', 80000, 'procedure', 'Dentist: ₱800 — Metal Braces Package 1 installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Metal Braces%Package 2%', 'fixed', 160000, 'procedure', 'Dentist: ₱1,600 — Metal Braces Package 2 installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Metal Braces%Package 3%', 'fixed', 300000, 'procedure', 'Dentist: ₱3,000 — Metal Braces Package 3 installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Metal Braces%Adjust%', 'fixed', 15000, 'procedure', 'Dentist: ₱150 — Metal Braces adjustments');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Metal Braces%Upper%', 'fixed', 10000, 'procedure', 'Dentist: ₱100 — Metal Braces upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Metal Braces%Lower%', 'fixed', 10000, 'procedure', 'Dentist: ₱100 — Metal Braces upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Ceramic Braces%Install%', 'fixed', 200000, 'procedure', 'Dentist: ₱2,000 — Ceramic Braces installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Ceramic Braces%Adjust%', 'fixed', 30000, 'procedure', 'Dentist: ₱300 — Ceramic Braces adjustments');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Sapphire Braces%Install%', 'fixed', 300000, 'procedure', 'Dentist: ₱3,000 — Sapphire Braces installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Sapphire Braces%Adjust%', 'fixed', 30000, 'procedure', 'Dentist: ₱300 — Sapphire Braces adjustments');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Self-Ligating%Install%', 'fixed', 200000, 'procedure', 'Dentist: ₱2,000 — Local/Ceramic Self-Ligating installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Self-Ligating%Adjust%', 'fixed', 30000, 'procedure', 'Dentist: ₱300 — Local/Ceramic Self-Ligating adjustments');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Damon%Install%', 'fixed', 300000, 'procedure', 'Dentist: ₱3,000 — Damon Self-Ligating installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Damon%Adjust%', 'fixed', 30000, 'procedure', 'Dentist: ₱300 — Damon Self-Ligating adjustments');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Rebracket%', 'fixed', 10000, 'procedure', 'Dentist: ₱100 — Rebracket');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Removal%', 'percent', 3000, 'procedure', 'Dentist: 30% — Orthodontic removals');

-- ── RCT & Others ──────────────────────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Root Canal%', 'fixed', 150000, 'canal', 'Dentist: ₱1,500/canal — RCT');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Post and Core%', 'fixed', 50000, 'unit', 'Dentist: ₱500 each — Post & Core');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Teeth Whitening%', 'fixed', 100000, 'procedure', 'Dentist: ₱1,000 — Teeth Whitening');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Gingivectomy%', 'fixed', 20000, 'tooth', 'Dentist: ₱200/tooth — Gingivectomy');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Lip Reposition%', 'percent', 3000, 'procedure', 'Dentist: 30% — Lip Reposition');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Frenectomy%', 'percent', 3000, 'procedure', 'Dentist: 30% — Frenectomy');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'Hawley%', 'fixed', 50000, 'arch', 'Dentist: ₱500/arch — Hawley retainer');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Invisible%Retainer%', 'fixed', 50000, 'arch', 'Dentist: ₱500/arch — Invisible retainer');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Lingual%Retainer%', 'fixed', 100000, 'arch', 'Dentist: ₱1,000/arch — Lingual retainer');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Splint%', 'percent', 3000, 'procedure', 'Dentist: 30% — Splint');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'TMJ%Adjust%', 'fixed', 30000, 'procedure', 'Dentist: ₱300 — TMJ Adjustments');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Appliance%', 'percent', 3000, 'procedure', 'Dentist: 30% — Other Appliance');

-- ── Crowns & Dentures ─────────────────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, formula, notes)
VALUES ('primary', '%Denture%', 'percent', 3000, 'procedure', 'denture', 'Dentist: (Lab Fee + ₱1,000) × 30% — Denture formula');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%PFM%', 'fixed', 120000, 'unit', 'Dentist: ₱1,200/unit — PFM crown');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Ceramage%', 'fixed', 140000, 'unit', 'Dentist: ₱1,400/unit — Ceramage/Ti-Lite crown');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Ti-Lite%', 'fixed', 140000, 'unit', 'Dentist: ₱1,400/unit — Ti-Lite crown');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%E-max%', 'fixed', 250000, 'unit', 'Dentist: ₱2,500/unit — E-max crown');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Zirconia%', 'fixed', 300000, 'unit', 'Dentist: ₱3,000/unit — Zirconia crown');

-- ── Referrals ─────────────────────────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', 'TMJ%Referral%', 'fixed', 100000, 'procedure', 'Dentist: ₱1,000 — TMJ referral');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('primary', '%Implant%Referral%', 'fixed', 300000, 'procedure', 'Dentist: ₱3,000 — Implant referral');

-- ═══════════════════════════════════════════════════════════════════════════════
-- ASSISTING DENTIST COMMISSIONS (clinical_role = 'assisting')
-- Same rates as primary — the engine splits equally between primary + assisting
-- ═══════════════════════════════════════════════════════════════════════════════

-- ── General Services ──────────────────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Oral Prophylaxis', 'percent', 3000, 'procedure', 'Assisting dentist: 30% (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Restoration%Posterior%', 'fixed', 15000, 'surface', 'Assisting dentist: ₱150/surface (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Restoration%Anterior%', 'fixed', 20000, 'surface', 'Assisting dentist: ₱200/surface (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Onlay%', 'fixed', 100000, 'procedure', 'Assisting dentist: ₱1,000 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Inlay%', 'fixed', 100000, 'procedure', 'Assisting dentist: ₱1,000 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Fluoride%', 'fixed', 20000, 'procedure', 'Assisting dentist: ₱200 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Extraction%', 'percent', 3000, 'procedure', 'Assisting dentist: 30% (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Odontectomy%', 'percent', 3000, 'procedure', 'Assisting dentist: 30% (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Direct Veneer%', 'percent', 3000, 'procedure', 'Assisting dentist: 30% (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Consultation%', 'percent', 3000, 'procedure', 'Assisting dentist: 30% (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Dental Cert%', 'percent', 3000, 'procedure', 'Assisting dentist: 30% (split with primary)');

-- ── Orthodontics ──────────────────────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Metal Braces%Package 1%', 'fixed', 80000, 'procedure', 'Assisting dentist: ₱800 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Metal Braces%Package 2%', 'fixed', 160000, 'procedure', 'Assisting dentist: ₱1,600 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Metal Braces%Package 3%', 'fixed', 300000, 'procedure', 'Assisting dentist: ₱3,000 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Metal Braces%Adjust%', 'fixed', 15000, 'procedure', 'Assisting dentist: ₱150 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Metal Braces%Upper%', 'fixed', 10000, 'procedure', 'Assisting dentist: ₱100 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Metal Braces%Lower%', 'fixed', 10000, 'procedure', 'Assisting dentist: ₱100 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Ceramic Braces%Install%', 'fixed', 200000, 'procedure', 'Assisting dentist: ₱2,000 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Ceramic Braces%Adjust%', 'fixed', 30000, 'procedure', 'Assisting dentist: ₱300 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Sapphire Braces%Install%', 'fixed', 300000, 'procedure', 'Assisting dentist: ₱3,000 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Sapphire Braces%Adjust%', 'fixed', 30000, 'procedure', 'Assisting dentist: ₱300 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Self-Ligating%Install%', 'fixed', 200000, 'procedure', 'Assisting dentist: ₱2,000 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Self-Ligating%Adjust%', 'fixed', 30000, 'procedure', 'Assisting dentist: ₱300 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Damon%Install%', 'fixed', 300000, 'procedure', 'Assisting dentist: ₱3,000 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Damon%Adjust%', 'fixed', 30000, 'procedure', 'Assisting dentist: ₱300 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Rebracket%', 'fixed', 10000, 'procedure', 'Assisting dentist: ₱100 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Removal%', 'percent', 3000, 'procedure', 'Assisting dentist: 30% (split with primary)');

-- ── RCT & Others ──────────────────────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Root Canal%', 'fixed', 150000, 'canal', 'Assisting dentist: ₱1,500/canal (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Post and Core%', 'fixed', 50000, 'unit', 'Assisting dentist: ₱500 each (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Teeth Whitening%', 'fixed', 100000, 'procedure', 'Assisting dentist: ₱1,000 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Gingivectomy%', 'fixed', 20000, 'tooth', 'Assisting dentist: ₱200/tooth (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Lip Reposition%', 'percent', 3000, 'procedure', 'Assisting dentist: 30% (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Frenectomy%', 'percent', 3000, 'procedure', 'Assisting dentist: 30% (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'Hawley%', 'fixed', 50000, 'arch', 'Assisting dentist: ₱500/arch (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Invisible%Retainer%', 'fixed', 50000, 'arch', 'Assisting dentist: ₱500/arch (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Lingual%Retainer%', 'fixed', 100000, 'arch', 'Assisting dentist: ₱1,000/arch (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Splint%', 'percent', 3000, 'procedure', 'Assisting dentist: 30% (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'TMJ%Adjust%', 'fixed', 30000, 'procedure', 'Assisting dentist: ₱300 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Appliance%', 'percent', 3000, 'procedure', 'Assisting dentist: 30% (split with primary)');

-- ── Crowns & Dentures ─────────────────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, formula, notes)
VALUES ('assisting', '%Denture%', 'percent', 3000, 'procedure', 'denture', 'Assisting dentist: (Lab Fee + ₱1,000) × 30% (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%PFM%', 'fixed', 120000, 'unit', 'Assisting dentist: ₱1,200/unit (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Ceramage%', 'fixed', 140000, 'unit', 'Assisting dentist: ₱1,400/unit (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Ti-Lite%', 'fixed', 140000, 'unit', 'Assisting dentist: ₱1,400/unit (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%E-max%', 'fixed', 250000, 'unit', 'Assisting dentist: ₱2,500/unit (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Zirconia%', 'fixed', 300000, 'unit', 'Assisting dentist: ₱3,000/unit (split with primary)');

-- ── Referrals ─────────────────────────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', 'TMJ%Referral%', 'fixed', 100000, 'procedure', 'Assisting dentist: ₱1,000 (split with primary)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assisting', '%Implant%Referral%', 'fixed', 300000, 'procedure', 'Assisting dentist: ₱3,000 (split with primary)');

-- ═══════════════════════════════════════════════════════════════════════════════
-- ASSISTANT COMMISSIONS (clinical_role = 'assistant')
-- 1st assistant (suctions, surgeon's right hand)
-- ═══════════════════════════════════════════════════════════════════════════════

-- ── Orthodontics (Installations) ──────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Metal Braces%Package 1%', 'fixed', 10000, 'procedure', 'Assistant: ₱100 — Metal Braces Package 1');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Metal Braces%Package 2%', 'fixed', 20000, 'procedure', 'Assistant: ₱200 — Metal Braces Package 2');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Metal Braces%Package 3%', 'fixed', 35000, 'procedure', 'Assistant: ₱350 — Metal Braces Package 3');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Ceramic Braces%Install%', 'fixed', 10000, 'procedure', 'Assistant: ₱100 — Ceramic Braces installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Sapphire Braces%Install%', 'fixed', 20000, 'procedure', 'Assistant: ₱200 — Sapphire Braces installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', '%Self-Ligating%Install%', 'fixed', 20000, 'procedure', 'Assistant: ₱200 — Local/Ceramic Self-Ligating installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Damon%Install%', 'fixed', 20000, 'procedure', 'Assistant: ₱200 — Damon Self-Ligating installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Metal Braces%Upper%', 'fixed', 5000, 'procedure', 'Assistant: ₱50 — Metal upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Metal Braces%Lower%', 'fixed', 5000, 'procedure', 'Assistant: ₱50 — Metal upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Ceramic Braces%Upper%', 'fixed', 5000, 'procedure', 'Assistant: ₱50 — Ceramic upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Ceramic Braces%Lower%', 'fixed', 5000, 'procedure', 'Assistant: ₱50 — Ceramic upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Sapphire Braces%Upper%', 'fixed', 5000, 'procedure', 'Assistant: ₱50 — Sapphire upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', 'Sapphire Braces%Lower%', 'fixed', 5000, 'procedure', 'Assistant: ₱50 — Sapphire upper/lower only');

-- ── General Dentistry ─────────────────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', '%Crown%', 'fixed', 10000, 'procedure', 'Assistant: ₱100 — FPD/Crown per prep procedure');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', '%Bridge%', 'fixed', 10000, 'procedure', 'Assistant: ₱100 — FPD/Bridge per prep procedure');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', '%Odontectomy%', 'fixed', 10000, 'tooth', 'Assistant: ₱100/tooth — Odontectomy');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, threshold_cents, threshold_scope, notes)
VALUES ('assistant', '%Restoration%', 'fixed', 10000, 'procedure', 400000, 'record', 'Assistant: ₱100 — Restoration (only when patient total > ₱4,000 per record)');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant', '%X-ray%', 'fixed', 5000, 'procedure', 'Assistant: ₱50 — X-ray');

-- ═══════════════════════════════════════════════════════════════════════════════
-- 2ND ASSISTANT COMMISSIONS (clinical_role = 'assistant_2')
-- 2nd assistant (roving) — only earns on odontectomy
-- ═══════════════════════════════════════════════════════════════════════════════

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('assistant_2', '%Odontectomy%', 'fixed', 5000, 'tooth', '2nd Assistant: ₱50/tooth — Odontectomy (roving assistant)');

-- ═══════════════════════════════════════════════════════════════════════════════
-- RECEPTIONIST COMMISSIONS (clinical_role = 'receptionist')
-- Only earns on orthodontic installations
-- ═══════════════════════════════════════════════════════════════════════════════

-- ── Orthodontics (Installations) ──────────────────────────────────────────────

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Metal Braces%Package 1%', 'fixed', 5000, 'procedure', 'Receptionist: ₱50 — Metal Braces Package 1');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Metal Braces%Package 2%', 'fixed', 10000, 'procedure', 'Receptionist: ₱100 — Metal Braces Package 2');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Metal Braces%Package 3%', 'fixed', 20000, 'procedure', 'Receptionist: ₱200 — Metal Braces Package 3');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Ceramic Braces%Install%', 'fixed', 5000, 'procedure', 'Receptionist: ₱50 — Ceramic Braces installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Sapphire Braces%Install%', 'fixed', 10000, 'procedure', 'Receptionist: ₱100 — Sapphire Braces installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', '%Self-Ligating%Install%', 'fixed', 10000, 'procedure', 'Receptionist: ₱100 — Local/Ceramic Self-Ligating installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Damon%Install%', 'fixed', 10000, 'procedure', 'Receptionist: ₱100 — Damon Self-Ligating installation');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Metal Braces%Upper%', 'fixed', 2500, 'procedure', 'Receptionist: ₱25 — Metal upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Metal Braces%Lower%', 'fixed', 2500, 'procedure', 'Receptionist: ₱25 — Metal upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Ceramic Braces%Upper%', 'fixed', 2500, 'procedure', 'Receptionist: ₱25 — Ceramic upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Ceramic Braces%Lower%', 'fixed', 2500, 'procedure', 'Receptionist: ₱25 — Ceramic upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Sapphire Braces%Upper%', 'fixed', 2500, 'procedure', 'Receptionist: ₱25 — Sapphire upper/lower only');

INSERT INTO commission_rules (clinical_role, procedure_match, rate_type, rate_value, per_unit_type, notes)
VALUES ('receptionist', 'Sapphire Braces%Lower%', 'fixed', 2500, 'procedure', 'Receptionist: ₱25 — Sapphire upper/lower only');

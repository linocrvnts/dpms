-- Bootstrap Internal: Link Commission Rules to Treatments
-- Description: Link existing seeded commission rules to their corresponding treatment_id
--              and populate the category field from the treatment catalogue.

-- ═══════════════════════════════════════════════════════════════════════════════
-- Link rules to treatments by matching procedure_match patterns to treatment names.
-- After this migration, most rules will have a treatment_id set, making exact
-- matching the primary mode instead of pattern matching.
-- ═══════════════════════════════════════════════════════════════════════════════

-- ── General Services ──────────────────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Oral Prophylaxis'),
       category = 'Preventive'
WHERE procedure_match = 'Oral Prophylaxis' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Consultation'),
       category = 'General Dentistry'
WHERE procedure_match = 'Consultation%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Dental Certificate'),
       category = 'General Dentistry'
WHERE procedure_match = '%Dental Cert%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Fluoride Treatment'),
       category = 'Preventive'
WHERE procedure_match = 'Fluoride%' AND treatment_id IS NULL;

-- ── Restorations ──────────────────────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Restoration — Posterior'),
       category = 'Restorative'
WHERE procedure_match = 'Restoration%Posterior%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Restoration — Anterior'),
       category = 'Restorative'
WHERE procedure_match = 'Restoration%Anterior%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Onlay'),
       category = 'Restorative'
WHERE procedure_match = '%Onlay%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Inlay'),
       category = 'Restorative'
WHERE procedure_match = '%Inlay%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Direct Veneer'),
       category = 'Restorative'
WHERE procedure_match = 'Direct Veneer%' AND treatment_id IS NULL;

-- ── Oral Surgery ──────────────────────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Simple Extraction'),
       category = 'Oral Surgery'
WHERE procedure_match = '%Extraction%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Impacted Tooth (Odontectomy)'),
       category = 'Oral Surgery'
WHERE procedure_match = '%Odontectomy%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Frenectomy'),
       category = 'Oral Surgery'
WHERE procedure_match = 'Frenectomy%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Lip Reposition'),
       category = 'Oral Surgery'
WHERE procedure_match = 'Lip Reposition%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Gingivectomy'),
       category = 'Periodontal'
WHERE procedure_match = 'Gingivectomy%' AND treatment_id IS NULL;

-- ── Endodontics ───────────────────────────────────────────────────────────────

-- Root Canal rules match both mono and multi-rooted — keep as pattern
-- (cannot link to a single treatment_id)
UPDATE commission_rules SET category = 'Endodontics'
WHERE procedure_match = '%Root Canal%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Post and Core Build-up'),
       category = 'Restorative'
WHERE procedure_match = 'Post and Core%' AND treatment_id IS NULL;

-- ── Orthodontics — Metal Braces ───────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Metal Braces — Package 1 Installation'),
       category = 'Orthodontics'
WHERE procedure_match = 'Metal Braces%Package 1%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Metal Braces — Package 2 Installation'),
       category = 'Orthodontics'
WHERE procedure_match = 'Metal Braces%Package 2%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Metal Braces — Package 3 Installation'),
       category = 'Orthodontics'
WHERE procedure_match = 'Metal Braces%Package 3%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Metal Braces — Adjustment'),
       category = 'Orthodontics'
WHERE procedure_match = 'Metal Braces%Adjust%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Metal Braces — Upper Only'),
       category = 'Orthodontics'
WHERE procedure_match = 'Metal Braces%Upper%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Metal Braces — Lower Only'),
       category = 'Orthodontics'
WHERE procedure_match = 'Metal Braces%Lower%' AND treatment_id IS NULL;

-- ── Orthodontics — Ceramic Braces ─────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Ceramic Braces — Installation'),
       category = 'Orthodontics'
WHERE procedure_match = 'Ceramic Braces%Install%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Ceramic Braces — Adjustment'),
       category = 'Orthodontics'
WHERE procedure_match = 'Ceramic Braces%Adjust%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Ceramic Braces — Upper Only'),
       category = 'Orthodontics'
WHERE procedure_match = 'Ceramic Braces%Upper%' AND treatment_id IS NULL AND clinical_role = 'assistant';

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Ceramic Braces — Lower Only'),
       category = 'Orthodontics'
WHERE procedure_match = 'Ceramic Braces%Lower%' AND treatment_id IS NULL AND clinical_role = 'assistant';

-- ── Orthodontics — Sapphire Braces ────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Sapphire Braces — Installation'),
       category = 'Orthodontics'
WHERE procedure_match = 'Sapphire Braces%Install%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Sapphire Braces — Adjustment'),
       category = 'Orthodontics'
WHERE procedure_match = 'Sapphire Braces%Adjust%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Sapphire Braces — Upper Only'),
       category = 'Orthodontics'
WHERE procedure_match = 'Sapphire Braces%Upper%' AND treatment_id IS NULL AND clinical_role = 'assistant';

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Sapphire Braces — Lower Only'),
       category = 'Orthodontics'
WHERE procedure_match = 'Sapphire Braces%Lower%' AND treatment_id IS NULL AND clinical_role = 'assistant';

-- ── Orthodontics — Self-Ligating ──────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Self-Ligating Braces — Installation'),
       category = 'Orthodontics'
WHERE procedure_match = '%Self-Ligating%Install%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Self-Ligating Braces — Adjustment'),
       category = 'Orthodontics'
WHERE procedure_match = '%Self-Ligating%Adjust%' AND treatment_id IS NULL;

-- ── Orthodontics — Damon ──────────────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Damon Self-Ligating — Installation'),
       category = 'Orthodontics'
WHERE procedure_match = 'Damon%Install%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Damon Self-Ligating — Adjustment'),
       category = 'Orthodontics'
WHERE procedure_match = 'Damon%Adjust%' AND treatment_id IS NULL;

-- ── Orthodontics — Other ──────────────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Rebracket'),
       category = 'Orthodontics'
WHERE procedure_match = 'Rebracket%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Orthodontic Removal'),
       category = 'Orthodontics'
WHERE procedure_match = '%Removal%' AND treatment_id IS NULL;

-- ── Retainers & Appliances ────────────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Hawley Retainer'),
       category = 'Orthodontics'
WHERE procedure_match = 'Hawley%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Invisible Retainer'),
       category = 'Orthodontics'
WHERE procedure_match = '%Invisible%Retainer%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Lingual Retainer'),
       category = 'Orthodontics'
WHERE procedure_match = '%Lingual%Retainer%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'TMJ Splint'),
       category = 'Specialized'
WHERE procedure_match = '%Splint%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'TMJ Adjustment'),
       category = 'Specialized'
WHERE procedure_match = 'TMJ%Adjust%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Other Appliance'),
       category = 'Orthodontics'
WHERE procedure_match = '%Appliance%' AND treatment_id IS NULL;

-- ── Crowns & Dentures ─────────────────────────────────────────────────────────

-- Denture rules use pattern to match all denture variants — keep as pattern
UPDATE commission_rules SET category = 'Prosthodontics'
WHERE procedure_match = '%Denture%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'PFM Crown'),
       category = 'Prosthodontics'
WHERE procedure_match = '%PFM%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Ceramage Crown'),
       category = 'Prosthodontics'
WHERE procedure_match = '%Ceramage%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Ti-Lite Crown'),
       category = 'Prosthodontics'
WHERE procedure_match = '%Ti-Lite%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'E-max Crown'),
       category = 'Prosthodontics'
WHERE procedure_match = '%E-max%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Zirconia Crown'),
       category = 'Prosthodontics'
WHERE procedure_match = '%Zirconia%' AND treatment_id IS NULL;

-- ── Specialized ───────────────────────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Teeth Whitening'),
       category = 'Specialized'
WHERE procedure_match = 'Teeth Whitening%' AND treatment_id IS NULL;

-- ── Referrals ─────────────────────────────────────────────────────────────────

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'TMJ Referral'),
       category = 'Referrals'
WHERE procedure_match = 'TMJ%Referral%' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Implant Referral'),
       category = 'Referrals'
WHERE procedure_match = '%Implant%Referral%' AND treatment_id IS NULL;

-- ── Diagnostics ───────────────────────────────────────────────────────────────

UPDATE commission_rules SET category = 'Diagnostics'
WHERE procedure_match = '%X-ray%' AND treatment_id IS NULL;

-- ── Assistant — Crown/Bridge (pattern rules, match multiple treatments) ───────

UPDATE commission_rules SET category = 'Prosthodontics'
WHERE procedure_match = '%Crown%' AND clinical_role = 'assistant' AND treatment_id IS NULL;

UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = 'Fixed Bridge'),
       category = 'Prosthodontics'
WHERE procedure_match = '%Bridge%' AND clinical_role = 'assistant' AND treatment_id IS NULL;

-- ── Assistant — Restoration (pattern with threshold) ──────────────────────────

UPDATE commission_rules SET category = 'Restorative'
WHERE procedure_match = '%Restoration%' AND clinical_role = 'assistant' AND treatment_id IS NULL;

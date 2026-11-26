-- ARCHIVE X — Initial fictional demonstration dossiers (idempotent seed)

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM case_files) THEN
        INSERT INTO case_files (
            case_code,
            title,
            category,
            location,
            incident_date,
            summary,
            description,
            evidence_url,
            status,
            classification
        )
        VALUES
        (
            'AX-' || TO_CHAR(CURRENT_DATE, 'YYYY') || '-' || LPAD(nextval('case_code_seq')::text, 4, '0'),
            'Sub-Basalt Harmonic Transmission 44-B',
            'UNKNOWN_SIGNAL',
            'Sector Kestrel-9, Boreal Shelf',
            DATE '2026-03-14',
            'Persistent 14.2 Hz narrowband oscillation recorded beneath an abandoned geomagnetic array during atmospheric silence.',
            'Automated hydrophone and ELF receivers at Station Kestrel-9 logged a coherent 14.2 Hz modulation lasting 47 minutes. Spectral analysis revealed repeating prime-interval pauses that ceased precisely when local solar telemetry resumed. No known orbital or submarine transmitter matches the phase profile.',
            'https://example.org/archive-x/telemetry/kestrel-44b',
            'INVESTIGATING',
            'CLASSIFIED'
        ),
        (
            'AX-' || TO_CHAR(CURRENT_DATE, 'YYYY') || '-' || LPAD(nextval('case_code_seq')::text, 4, '0'),
            'Chronometric Drift in Relay Vault Seven',
            'TEMPORAL_ANOMALY',
            'Vespera Sub-Station, Sector North',
            DATE '2026-05-02',
            'Redundant rubidium clocks inside a sealed subterranean relay drifted 11.4 seconds ahead of external UTC reference.',
            'Three independent atomic timing modules isolated inside Faraday shielding recorded identical forward drift without power interruption or thermal excursion. Maintenance logs show consecutive timestamp overlaps on optical tape backups collected during the same 18-minute window.',
            NULL,
            'OPEN',
            'RESTRICTED'
        ),
        (
            'AX-' || TO_CHAR(CURRENT_DATE, 'YYYY') || '-' || LPAD(nextval('case_code_seq')::text, 4, '0'),
            'Vitreous Monolith Recovery Near Salt Basin',
            'UNIDENTIFIED_OBJECT',
            'Sector Kestrel-9, Boreal Shelf',
            DATE '2026-06-19',
            'Non-magnetic obsidian-like cylinder recovered from dry salt flats exhibiting zero thermal conductivity under laser probe.',
            'Field survey teams retrieved a 1.8-meter geometric artifact embedded vertically in undisturbed evaporite crust. Mass spectrometry showed an amorphous silicate lattice with trace isotopic ratios inconsistent with terrestrial igneous formations. Stored under containment protocol.',
            'https://example.org/archive-x/artifacts/salt-basin-03',
            'OPEN',
            'CLASSIFIED'
        ),
        (
            'AX-' || TO_CHAR(CURRENT_DATE, 'YYYY') || '-' || LPAD(nextval('case_code_seq')::text, 4, '0'),
            'Noctilucent Corridor Over Drydock 12',
            'ENVIRONMENTAL_EVENT',
            'Vespera Sub-Station, Sector North',
            DATE '2026-08-07',
            'Localized vertical column of ionized mist formed in clear air above an inactive maritime basin for nine minutes.',
            'Dual infrared cameras captured a sharply bounded luminous column maintaining an internal temperature 14 degrees below ambient air. Barometric sensors recorded a brief pressure step without wind shear. Ambient ionization returned to baseline shortly after dissipation.',
            NULL,
            'RESOLVED',
            'PUBLIC'
        ),
        (
            'AX-' || TO_CHAR(CURRENT_DATE, 'YYYY') || '-' || LPAD(nextval('case_code_seq')::text, 4, '0'),
            'Acoustic Echo Log from Watchtower Meridian',
            'UNEXPLAINED_TESTIMONY',
            'Meridian Ridge Listening Post',
            DATE '2026-09-23',
            'Two night-shift observers independently transcribed identical synthetic callsigns prior to any radio receiver activation.',
            'Written duty logs submitted separately by two watch officers document a sequence of six phonetic numerals heard through structural concrete walls. Post-inspection confirmed all transceiver power buses were locked out for scheduled maintenance at the time of the report.',
            NULL,
            'ARCHIVED',
            'RESTRICTED'
        );
    END IF;
END $$;

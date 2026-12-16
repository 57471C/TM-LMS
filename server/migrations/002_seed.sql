-- Dev directory used when SWP_BASE_URL is unset.
-- sample.mp4 in the video folder is about 5.1s, so the gates sit inside it.

INSERT INTO employees (staff_id, name, work_area) VALUES
    ('1001', 'Jane Carter', 'Workshop'),
    ('1002', 'Sam Nguyen', 'Warehouse'),
    ('1003', 'Alex Reid', 'Workshop')
ON CONFLICT (staff_id) DO NOTHING;

INSERT INTO modules (id, doc_id, title, work_area, visible, video_filename) VALUES
    ('11111111-1111-4111-8111-111111111111', 'SWP-1001', 'Manual Handling Refresher', 'Workshop', TRUE, 'sample.mp4'),
    ('22222222-2222-4222-8222-222222222222', 'SWP-1002', 'Site Induction', NULL, TRUE, 'sample.mp4'),
    ('33333333-3333-4333-8333-333333333333', 'SWP-1003', 'Draft - not published', 'Workshop', FALSE, 'sample.mp4')
ON CONFLICT (doc_id) DO NOTHING;

INSERT INTO segments (id, module_id, position, title, start_seconds, gate_seconds) VALUES
    ('a1111111-1111-4111-8111-111111111111', '11111111-1111-4111-8111-111111111111', 0, 'Assess the load', 0, 2.2),
    ('a1111111-1111-4111-8111-111111111112', '11111111-1111-4111-8111-111111111111', 1, 'Lift and move', 2.2, 4.6),
    ('a2222222-2222-4222-8222-222222222222', '22222222-2222-4222-8222-222222222222', 0, 'Alarm', 0, 4.2),
    ('a3333333-3333-4333-8333-333333333333', '33333333-3333-4333-8333-333333333333', 0, 'Draft gate', 0, 4.0)
ON CONFLICT (id) DO NOTHING;

INSERT INTO questions (id, segment_id, position, prompt, choices, correct_index) VALUES
    (
        'b1111111-1111-4111-8111-111111111201',
        'a1111111-1111-4111-8111-111111111111',
        0,
        'What do you check before you lift?',
        '["The weight, the path, and where you will put it down","Only the colour of the box","Whether someone else is watching"]'::jsonb,
        0
    ),
    (
        'b1111111-1111-4111-8111-111111111202',
        'a1111111-1111-4111-8111-111111111111',
        1,
        'A team lift is required when:',
        '["One person cannot safely handle the load","The load is painted yellow","You are in a hurry"]'::jsonb,
        0
    ),
    (
        'b1111111-1111-4111-8111-111111111203',
        'a1111111-1111-4111-8111-111111111112',
        0,
        'When should you twist your back while carrying a load?',
        '["Never. Turn your feet instead","When you need to hurry","Only above shoulder height"]'::jsonb,
        0
    ),
    (
        'b2222222-2222-4222-8222-222222222201',
        'a2222222-2222-4222-8222-222222222222',
        0,
        'Where do you go when the evacuation alarm sounds?',
        '["The signed assembly point","Back to the crib room","The nearest office"]'::jsonb,
        0
    ),
    (
        'b3333333-3333-4333-8333-333333333201',
        'a3333333-3333-4333-8333-333333333333',
        0,
        'This draft module is hidden. What is it for?',
        '["Admin preview before it is shown","A scored assessment","Offline study"]'::jsonb,
        0
    )
ON CONFLICT (id) DO NOTHING;

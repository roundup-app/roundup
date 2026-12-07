-- SCL8775: how many pads a clear removed, so a restore link reads exactly that many receipts.
CREATE TABLE clear_pads (operation TEXT PRIMARY KEY, pads INTEGER NOT NULL);

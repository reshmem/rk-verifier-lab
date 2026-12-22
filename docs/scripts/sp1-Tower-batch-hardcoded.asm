# sp1-Tower-batch / hardcoded / 58 redeem script bytes
# Decimal byte offset, then Kaspa instructions. Push data is hexadecimal.
00000  OpData4 0x0100007f OpData26 0x0203000000000000000200000000010000000000000000000000
00032  OpFieldDefine
00033  OpFalse OpData2 0x6005 OpTxPayloadSubstr
00038  OpData2 0x6005 OpData2 0xb806 OpTxPayloadSubstr
00045  OpData1 0x56 OpTrue OpFieldDot
00049  OpData2 0xb806 OpData2 0xc806 OpTxPayloadSubstr
00056  OpEqualVerify
00057  OpTrue
